# Development log

The linked archive contains entries 1–273 covering the reference audit, translation experiments, host services, startup, title, controls and early Start Game investigations through December 1, 2026. Entries from December 10 onward follow in full.

[Full historical record in the private archive](https://github.com/D4rkFl4sh/RBO-Native/blob/820509c73d3522c7b4dfa772b8b2d831d3031a99/docs/development/CHANGELOG.md)

## 2026-12-10 — 274: Avoid constructing an x87 error on successful reads

- Updated `X87State::top_bits` in `crates/rbo-runtime/src/x87.rs` to construct
  the existing empty-stack error only on failure. Successful reads return the
  same value from the top of the x87 stack.
- The Stage 8 Area 2 stack capture attributed 271 of 290 Windows heap samples
  to this function. Verified the one-line source change and the SHA-256 of the
  existing selected runtime. No build or gameplay run was performed.
- The APS impact remains to be measured after updating the developer build.

## 2026-12-10 — 275: Capture individual gameplay frame intervals

- Added an opt-in, Stage 8 Area 2 frame trace to the Windows gameplay metrics
  and enabled it in the developer runner when logging is enabled. Each
  accepted interval records its end on the Windows QPC clock, its duration,
  and its simulation update count, including zero.
- The trace holds up to 32,768 intervals in memory and writes them to the
  existing session log at normal shutdown. Updated the local stack sampler
  to store raw QPC ticks and clock frequency.
- Verified Rust and PowerShell syntax, the sampler clock against a standalone
  fixture, and the selected runtime SHA-256. The initial formatter invocation
  triggered rustup to install its minimal toolchain in the default cache.
  Verification used the project's existing formatter. The game was not built
  or run. The next developer build requires a gameplay capture for validation.

## 2026-12-10 — 276: Write live diagnostics on a background thread

- Added `rbo-diagnostics` and connected the live session's FPS, APS, area,
  frame, AOT, memory, prefetch, and Vulkan telemetry to its FIFO queue.
  The worker writes to the existing stderr stream. The session drains the
  final records and joins the worker before native cleanup. The workspace
  manifest and lockfile include the new internal library.
- Telemetry still reads the same counters and timestamps and uses the same
  message format. The standalone diagnostic fixture verified 8,000 records
  in order per producer and a complete frame batch before shutdown. Verified
  Rust syntax, offline locked dependency resolution, and the currently selected
  executable SHA-256. No game build or gameplay run was performed.
- The queue keeps pending records in memory, so a forced termination can
  interrupt output. The impact on the Stage 8 Area 2 APS 1% low is pending
  a developer build and a comparable combat run.

## 2026-12-10 — 277: Reuse checked output spans for x87 matrices

- The Stage 8 Area 2 trace showed translated guest work in seven of eleven
  sampled stacks within the slowest combat intervals, including the scratch
  x87 matrix path. Two stacks sampled a host sleep. The capture does not
  establish the duration of each call.
- Updated the two affine 3x3 paths in `crates/rbo-runtime/src/machine.rs` to
  check the writable output once and store through that span. The existing
  matrix calculation changes FPU status only on success, so the paths can
  reuse it without cloning the FPU. Output padding, operation order, and the
  scalar fallback are preserved.
- In eleven alternating isolated trials, median time fell 9.1% for the scratch
  path and 5.0% for the other affine path with identical bytes, status,
  registers, and step counts. A general page-routing candidate regressed the
  lookup benchmark and was discarded. The runtime suite passed 161 tests with
  one existing ignored test. The selected executable remains unchanged.
- No game build or live APS measurement was produced. Stage 8 Area 2 will be
  measured after the user updates the developer build.

## 2026-12-10 — 278: Avoid copying x87 stack for a vertex transform

- Stage 8 Area 2 had six guest-dispatch stacks among ten samples in the
  slowest combat frames. Four samples included guest memory work. The
  sampled vertex path included its ordered x87 products. Driver activity
  and a host sleep also appeared, so the tail has no single established cause.
- Updated `machine.rs` and `x87.rs` to validate vertex operands up front,
  preserve only status for a possible scalar fallback, and store three
  results directly into the already checked destination. Kept the original
  operations, order, and extended-precision depth comparison.
- The vertex kernel median improved by 1.3–2.0% across two alternating
  synthetic runs. Output and status matched. General memory fast paths and
  an alternative two-row batch were discarded after mixed-case regressions.
  The runtime suite passed 161 tests, with one existing ignored test.
- No game build. The selected executable hash remained unchanged.
  A new gameplay capture will measure the effect against 53.54 APS 1% low.

## 2026-12-10 — 279: Prepare Windows source and signed local update staging

- Rewrote the English README with status bars, goals, FAQ, and issue guidance.
  Added a bug template, root changelog, private GitHub audit and update design,
  and expanded ignore rules for private evidence, credentials, and generated
  output. Kept the prior technical history and checkpoint records.
- Added the Windows Rust update stager, a conditional local verification
  button in the launcher, and a signed synthetic update fixture. The Windows
  workflow runs source checks and the fixture with read-only permissions
  and no publication step.
- Verified 345 Rust tests, 35 Python tests, launcher syntax, locked
  dependencies, and valid/rejected signed local staging. No game build,
  source commit, remote, tag, or release was created. Production delivery,
  dependency bootstrap, and validated activation require further work.

## 2026-12-10 - 280: Confirm the MIT copyright notice

- Set the holder to D4rkFl4sh and year to 2026. Audited the first-commit candidates, including the log exclusions. No staging, commit, or upload.

## 2026-12-11 - 281: Live window input, shutdown and minimize handling

- In crates/rbo-host-win32/src/callback_probe.rs, consume Escape and client right-button messages before the legacy window handler. Preserve DirectInput bindings, X and Alt+F4. Accept queued minimize/restore commands and forward them to Windows, including the tester packet 0112/F020/350576.
- In crates/rbo-host-win32/src/ime_session.rs, defer live top-level main window destruction (return 00439E86) to owned host teardown after callbacks stop. This avoids the untranslated WM_DESTROY path at 00438D60 without masking execution errors. Keep auxiliary window and diagnostic behavior.
- Updated scripts/rbo_launcher.ps1, scripts/run_current_test.ps1 and scripts/portable_runner.ps1 to distinguish normal exits from unexpected termination or execution errors and preserve native exit codes.
- Verified 107 host tests and 35 Python tests passed, one skipped in each suite. Launcher validation and script parsing passed. Synthetic codes 0, 1 and -1073741819 produced expected classifications in both runners and the UI.
- No game build or interactive test. Retest menu exit, X, Alt+F4, Escape, right click, minimize/restore and switching to Word on the tester PC. The recorded minimize command does not identify the foreground application.

## 2026-12-11 - 282: Unified Windows launcher and private Testing updates

- Connected the developer Builds dialog and Portable-only Actualizar flow in scripts/rbo_launcher.ps1, rbo_builder.ps1, create_personal_build.ps1, build_portable.py and portable_runner.ps1. The portable runner checks the active core under the session lock and records its identity.
- Added signed local delta creation, inspection and reconstruction in crates/rbo-update/src/main.rs and delta.rs. Added scripts/new_testing_patch.ps1, tester_dialog.ps1, tester_update.ps1 and testing_feed.py for offline signing, individual bearer authorization, bounded download, artifact validation and activation. No GitHub source permission is needed.
- Updated .gitignore, README.md and docs/development/UPDATES.md. Added tests/test_testing_feed.py, tests/test_testing_feed.ps1 and tests/test_portable_launcher.py with synthetic inputs only.
- Verified the Rust updater test, optimized helper build, existing staging suite, 35 Python unit tests (one skipped), launcher and builder preflight, isolated packaging and refresh, Windows PowerShell background update and loopback service. Two versions activated. Invalid credentials, redirects, damaged updates, incompatible artifacts, concurrent play and downgrade attempts were rejected.
- No game build, real Portable refresh, remote deployment, release or publication. Real enrollment, rights review, HTTPS operations, manual UI and gameplay acceptance remain pending. The updater handles compatible cores only.

## 2026-12-11 - 283: Refresh the local Portable with the tester launcher

- Updated the ignored Portable copy using the same user interface template, tester dialog, update library, session runner, Release updater, instructions and portable-package.json inventory used by user packages. Left the selected game binary and assets unchanged.
- Verified all 95 package files with Verify-Portable.ps1 -Full, checked script syntax and launcher validation, and compared hashes for 79 UserData files excluding the session lock. No user file changed.
- No game launch or publication. The Testing channel still requires enrollment before remote downloads.

## 2026-12-11 - 284: Separate GitHub Testing channel

- Created the empty private D4rkFl4sh/RBO-Native-Updates repository and registered a read-only deploy key for the developer Portable. Generated the device key under LocalAppData and a separate non-exportable P-256 signing key in the Windows user key store. Enrolled .updates/testing and the ignored Portable with only the endpoint and public signing key.
- Added scripts/github_testing.ps1 and scripts/publish_testing_channel.ps1. Updated scripts/tester_dialog.ps1, tester_update.ps1 and build_portable.py for per-device enrollment, pinned SSH transport, version checks, signed activation and explicit publication approval. Updated README.md and docs/development/UPDATES.md.
- Added tests/test_github_channel.ps1 and extended tests/test_testing_feed.ps1 and tests/test_portable_launcher.py. Verified two synthetic local Git updates, repeat detection, HTTP regression checks, packaging and all 98 real Portable files. The live Windows PowerShell worker reached the empty private channel. The same read-only key was denied on the source repository.
- No real patch, source commit, release, log or build was uploaded. First live transfer and tester enrollment remain pending. Git for Windows and Windows OpenSSH Client are required for this transport.

## 2026-12-11 - 285: Sync approved Portable updates without releases

- Connected only the Update Portable build action in scripts/builder_job.ps1 and scripts/rbo_builder.ps1 to scripts/sync_portable_channel.ps1. Store compatible base executables and completion receipts locally under ignored .updates/bases. Sign and reconstruct each pending patch before pushing only the three update files to the private channel.
- Updated scripts/new_testing_patch.ps1, scripts/publish_testing_channel.ps1, tests/test_github_channel.ps1, README.md and docs/development/UPDATES.md. Disabled tag following and checked the reconstructed target digest.
- Local synthetic Git tests passed for two revisions, two base branches, skipped intermediate versions, duplicate suppression and zero tags. Verified script parsing, Builder preflight, authenticated remote listing and the unchanged real Portable with zero patches. No real upload, game compilation or release. First changed build transfer remains untested on GitHub.
## 2026-12-11 - 286: Set the development baseline to 0.1.25

- Set the workspace and first-party lock entries in Cargo.toml and Cargo.lock. Updated README.md, CHANGELOG.md and docs/development/UPDATES.md. Added scripts/project_version.ps1 and wired the version into rbo_launcher, rbo_builder, build_portable, session_process, run_current_test, portable_runner, new_testing_patch, tester_update and publish_testing_channel.
- Refreshed local Portable scripts, updater and package metadata. The game executable and historical logs remain unchanged. Version changes are manual and independent of monotonic Testing sequences.
- Updated test_update_staging, test_testing_feed, test_github_channel and test_portable_launcher. Locked updater build, staging, synthetic packaging, local signed updates and active version selection passed. No remote upload, release or game rebuild.

## 2026-12-11 - 287: Shared x87 conversion and entity transform paths

- Mambo's run-20261210-194115-5145fa7b on D3D11 showed 30.806/12.187 mean/low APS in Stage 1 Area 1 and 59.581/14.912 in Area 4. Grouping sampled AOT rows by the latest camera marker placed 0047010C, 004101D0 and 0040F825 among the top five in both. Samples do not isolate individual actors or establish total frame cost.
- In crates/rbo-runtime/src/x87.rs and machine.rs, truncate normalized in-range extended values directly with the original status and exception semantics. Keep FISTP for exceptional encodings. Reuse checked stack, matrix and projection destinations, preserving operand order and post-store reloads. Added differential, guard and alias tests.
- 164 runtime tests passed, one ignored. Two isolated optimized comparisons against the prior functions (11 alternating measured trials of 200,000 calls each, matching output/state snapshots) reduced median conversion time by 68%, matrix time by 14-15% and projection time by 13-16%. Synthetic harness retained under ignored out/maintenance/20261211-mambo-kernels. No change to AI, collisions or simulation scheduling. No game build, upload or live APS test. Selected executable hash verified unchanged. Retest both areas on the same tester device.

## 2026-12-11 - 288: Checked animation rotation setup and crowd microbenchmark

- Sampled AOT rows from Mambo's run-20261210-194115-5145fa7b and the reference PC identified 004108CD as a shared target. In crates/rbo-recomp/src/aot.rs, guard the 35-instruction prefix by its exact SHA-256 and REP MOVSD boundary. In crates/rbo-runtime/src/machine.rs and rotation.rs, reuse six table reads, preserve signed zeros, scratch padding, stack pushes, registers and x87 state. Retain scalar fallback and the original suffix.
- Runtime tests passed (166, two ignored by default), including 940 differential cases and seven rejection scenarios. Recompiler tests passed. Verified the prefix hash against the read-only PE and the existing generated image. The selected game executable stayed unchanged.
- Run the ignored bench_rotation_crowds runtime test in release mode with --ignored --nocapture. Nine alternating measured trials per size, 32,768 rotations each, yielded median scalar/fused ns per rotation of 150/55, 152/54 and 146/49 for synthetic groups of 8, 32 and 128. This measures rotation setup only. No gameplay build or APS claim. Next, regenerate the dev build and compare Stage 1 Areas 1 and 4 on each PC against its own baseline with matched settings, combat paths and logging.

## 2026-12-11 - 289: Deterministic 512-actor rotation stress test

- In crates/rbo-runtime/src/rotation.rs, simulate 512 independent phases at nine speeds with eight rotation setups each. Run cargo test --release -p rbo-runtime --lib bench_crowd_512 -- --ignored --nocapture. The harness is test-only. It measures neither AI, collisions, rendering nor full gameplay APS.
- Borrow the contiguous guest sine/cosine tables once per rotation instead of six separate lookups and combine the two prevalidated stack stores. Preserve checked scalar fallback and re-read current values each call.
- Three runs per version, 128 warm-up and 2,048 measured ticks each. Median of run medians fell from 207.8 to 116.4 microseconds per tick. Median p99 fell from 458.8 to 239.9 microseconds. All digests matched 65b3841d547f72c4. Runtime suite passed 167 tests, three ignored by default. Selected game binary unchanged. Validate actual gameplay on the reference PC and lower-end tester machines after recompilation.

## 2026-12-11 - 290: Live exit reporting and paired vertex projection

- The user manually closed menu-20261211-033328-188d1f8c in Stage 8 Area 8. Metrics completed before an allocator error without a drive fault. In crates/rbo-recomp/src/init_runner.rs.txt, report successful live sessions after host teardown and save flushing, before initialization-only pointer snapshots. Keep operation errors and non-live snapshots checked. Three isolated tests of the extracted branch with a released range passed (live success, operation error, diagnostic rejection). The exact stale pointer and real window close remain unverified.
- In crates/rbo-recomp/src/aot.rs and crates/rbo-runtime/src/machine.rs, combine the two reviewed 0040F825 projection axes with one preflight, ordered x87 calculations and rollback on rejection. Preserve individual fallbacks. Inline 0040F7B5 depth processing and share X/Y product setup in crates/rbo-runtime/src/x87.rs. Keep extended Z comparison and guest rounding.
- Added crates/rbo-runtime/src/projection_stress.rs. Run cargo test --release -p rbo-runtime --lib bench_projection_stress -- --ignored --nocapture. Test-only synthetic matrices include rotation and scale with alpha as payload, excluding rasterization, blending, AI and collisions. Three runs per version, 31 measured iterations after four warmups. Median CPU milliseconds per batch before/after both changes were 4.619/3.994 (512 eight-part actors), 1.145/0.992 (1,024 fragments), 0.606/0.501 (2,048 particles). Digests matched. The retained benchmark alternates separate and paired axes with optimized depth on both paths. One initial fragment run regressed, three repeats favored pairing.
- 198 runtime, numeric and recompiler tests passed, four ignored by default. Selected game binary hash unchanged. Next validate normal exit, Baphomet and low APS on matched hardware after user recompilation. No game build or gameplay performance claim.

## 2026-12-11 - 291: Shared texture conversion and idle record scanning

- Baseline menu-20261211-040743-88e9c374, Vulkan RTX 3050, normal exit code 0. Tavern mean FPS/APS 52.761/105.483, 1% lows 47.564/95.120, three presentation gaps totaling 9.312 s. Stage Select 60.130/120.146, lows 56.839/113.678. Title to tavern averaged 4.644 s, gameplay to tavern 6.227 s, tavern to selection 0.067 s. Selection to Stages 1, 6 and 8 took 6.965, 7.010 and 10.842 s to first presentation. Initialization averaged 8.268 of 8.272 s.
- Regression shortlist from all 19 recorded areas, sorted by 1% low APS. Columns are Stage/Area, mean FPS, low FPS, mean APS, low APS.

| Stage/Area | FPS | Low FPS | APS | Low APS |
| --- | ---: | ---: | ---: | ---: |
| 6/4 | 59.220 | 41.439 | 109.856 | 41.815 |
| 6/2 | 59.930 | 48.575 | 117.238 | 51.642 |
| 8/4 | 59.875 | 45.294 | 114.754 | 52.744 |
| 1/4 | 59.967 | 46.578 | 116.046 | 53.090 |
| 8/2 | 60.003 | 45.948 | 116.387 | 53.847 |
| 8/7 | 59.983 | 46.808 | 116.241 | 55.260 |

- Also track 1/1 for the 371.752 ms presentation gap and 42.142 low FPS. In 6/4 the slowest ten-second interval averaged 89.504 APS and 37.670 low APS.
- In crates/rbo-recomp/src/aot.rs and crates/rbo-runtime/src/channel_table.rs, batch four signature-checked 00414590 channel loops with exact ticks, shifts, alpha floor, flags and scalar fallback. In crates/rbo-runtime/src/machine.rs share one lazy 8 KiB row buffer, use current palette and color tables, retain final scalar pixel and avoid redundant empty scans on populated rows at 0045CAB6. No scene-specific behavior.
- 201 tests passed across runtime, numeric and recompiler suites, seven ignored by default. Isolated release measurements in ns, four tables scalar reference/grouped 14296/211, 256-pixel rows before/after 942/209, 996/256, 809/213 and 398/205. Eight idle records with 1 or 32 slots each 168/147 and 266/190. These exclude game startup, I/O and rendering. Selected executable unchanged. Recompile and retest matching transitions, tavern stalls and the shortlist before inferring gameplay gains.

## 2026-12-11 - 292: Mixed active and idle animation benchmark

- Extended the ignored bench_mixed_crowd test in crates/rbo-runtime/src/rotation.rs. Time the production empty-slot scan plus active ID collection separately from eight rotation setups per selected actor. Test 0/25/50/75/100 percent active, with contiguous or deterministically dispersed active IDs. No allocation in either timed phase.
- In memory.rs and rotation.rs borrow the checked matrix and stack destinations together, avoiding a second guest stack lookup. Allow inlining of the rotation path and the x87 load in x87.rs. Keep permissions, pending exception handling, instruction accounting and scalar fallback.
- Seven alternating release test process runs per version, 32 warmup ticks followed by 512 measured ticks per layout and ratio. Median of medians in microseconds, dispersed slots. At 0/128/256/384/512 active, traversal before was 0.2/4.2/6.3/6.3/6.4 and after was 0.2/4.3/7.1/7.2/6.9. Animation before was 0/27.9/53.7/81.0/112.1 and after was 0/22.0/45.6/68.5/91.1. At 256 contiguous active entries, traversal was 3.3/3.5 and animation was 56.2/44.0. All final digests matched for every configuration. Isolated CPU measurements; real gameplay APS to be validated.
- Runtime suite passed 174 tests. Eight benchmarks ignored by default. Only test executables were compiled. Reproduce with cargo test --release -p rbo-runtime --lib bench_mixed_crowd -- --ignored --nocapture.

## 2026-12-11 - 293: Shared x87 projection environment and matrix input checks

- Closed Stage 6 Area 4 capture in menu-20261211-131335-3e62aefb with exit code 0. Mean FPS/APS 59.077/110.561, global 1% lows 40.648/40.995 over 153.969 s. Previous capture menu-20261211-040743-88e9c374 recorded 59.220/109.856 and lows 41.439/41.815 over 88.298 s. Windows with the deepest APS drops repeatedly sampled 0040F825, 004101D0 and 00410590 near the top. Durations and combat timing differ.
- In crates/rbo-numeric-x87/src/lib.rs, crates/rbo-runtime/src/machine.rs and x87.rs, retain extended depth and reuse one x87 environment for both projection axes at 0040F825. Check matrix inputs once per word for 004101D0 and 00410590, preserving plan order and ignoring affine padding. Existing scalar fallbacks cover exceptional values or guarded memory and CPU state.
- Extended the test-only benchmark in crates/rbo-runtime/src/projection_stress.rs. Seven paired executions per version, each with 11 measured trials of 50,000 calls following warmup. Median ns per iteration before/after was 126.58/110.17 for paired projection with its setup, 191.95/81.24 for 4x4, and 119.74/43.93 for 3x3. Runtime and numeric suites passed 189 tests with nine ignored. Verified identical selected game executable hash. Gameplay FPS/APS gains remain to be measured.

## 2026-12-11 - 294: Geometry and timer costs in the Stage 6 Area 4 slowdown

- Capture menu-20261211-133200-94129671, line 806. The 10.007 s interval delivered 57.660 FPS, 92.435 APS, and 37.184 APS at the 1% low. Ordered dot attempts grew from 32.234M to 46.487M in the nearby CPU samples and source draw requests rose from 174,238 to 299,201 across the adjacent renderer reports. Vulkan CPU encode and submit rose from 172.044 to 180.636 ms per roughly 10-second report. Reporter boundaries are independent. The recurring projection and matrix samples indicate heavier guest CPU geometry. The timer comparison had the largest sampled duration in the nearby CPU window, with 101 samples and 134.6 microseconds accumulated versus 392 samples and 34.1 microseconds in the previous window. That spike does not establish the cause of the slowdown. GPU timing and OS scheduling are not measured here.
- In crates/rbo-recomp/src/aot.rs and crates/rbo-runtime/src/machine.rs, combine the signature-checked input reads and branches at 0045F9DA, preserving the signed high comparison, unsigned low comparison, flags, instruction budget and source PCs. Keep the individual blocks as fallback. Share the checked matrix input path at 00410430 and inline projection preflight at 0040F825 in machine.rs and x87.rs. Reverted experimental x87 instruction changes after the isolated workload slowed down.
- In crates/rbo-runtime/src/projection_stress.rs, checked timer edge combinations and budget/access fallback and compared the scratch matrix and status against ordered products with nonfinite padding. 205 tests passed, 10 ignored. Timer cost 21.17 to 6.32 ns per call in 11 alternating measured trials per path. Seven alternating baseline/final processes yielded 107.35 to 101.74 ns for isolated projection with setup, and 2.4%, 0.6%, 0.9% shorter mixed geometry benchmark medians for actors, fragments and particles. The latter small differences may be sensitive to timing variance. Gameplay impact remains to be measured. No game build produced.

## 2026-12-11 - 295: Build versions in the developer and player launchers

- The Builder shows the selected development version and packaged Portable version. Its editable version field applies to all four build actions. In scripts/project_version.ps1, validate three canonical unsigned numeric components, and use the workspace version for older selections. In scripts/builder_job.ps1, create_personal_build.ps1, build_initialization.ps1 and set_current_build.ps1, carry the chosen version into the corresponding artifact and selected-build metadata. The player launcher and logs read the selected version through scripts/rbo_launcher.ps1 and run_current_test.ps1.
- In scripts/build_portable.py and tester_update.ps1, preserve the chosen package version separately from launcher compatibility. The Portable player launcher reads the active Testing core when applicable and refreshes after the update dialog. In scripts/sync_portable_channel.ps1 and new_testing_patch.ps1, use the package version for signed core metadata and include version in publishing receipts so same-binary updates can carry a new version.
- Parsed modified PowerShell scripts, passed the Builder preflight, tested canonical and invalid inputs, and passed tests/test_portable_launcher.py with synthetic creation and update, version override, invalid-input rejection, and saved-data preservation. No game launched, game build produced or channel published. The current installed Portable receives the refreshed launcher scripts on its next packaging update.

## 2026-12-11 - 296: Shared projection offsets in the Stage 6 Area 4 hotspot

- In 0.1.26 run menu-20261211-140734-6e1c43ac, lines 778–812, the slow 10.012 s interval averaged 57.828 FPS and 96.380 APS with 37.517 at the 1% low for both. Ordered dot attempts rose from 26.711M to 47.940M across nearby CPU reports. Draw requests rose from 156,856 to 277,464 and measured Vulkan CPU encode/submit from 153.041 to 172.399 ms across nearby renderer reports. 0040F825 was the largest sampled AOT block, followed by 00410590, 004101D0 and 0040F7B5. Report windows are not perfectly aligned and give no GPU execution times.
- Group 0040F866 and 0040F889 within the reviewed 0040F825 block. In crates/rbo-recomp/src/aot.rs, retain the original depth pop, loop branch and signature-checked fallback. In crates/rbo-runtime/src/machine.rs and x87.rs and crates/rbo-numeric-x87/src/lib.rs, validate disjoint writes, read the translation words together and share one loaded origin and one x87 setup. Keep order, rounding per axis, sticky exceptions, guest counters and the scalar alias and error behavior. Discarded the alternative matrix product kernel after it benchmarked slower.
- In crates/rbo-runtime/src/projection_stress.rs, compare individual and paired stores across 240 cases with varying x87 modes and seven fallback cases. 206 tests passed, 11 ignored. bench_paired_offsets reported 142.38 vs 61.21 ns per vertex on this PC, 13 alternating measured trials of 50,000 vertices per path. Validated the AOT layout against the existing generated block. No game build, and the selected game executable hash is unchanged. Gameplay FPS/APS gains are unmeasured.

## 2026-12-11 - 297: Reuse live frame record lookups in the Stage 6 slowdown

- In 0.1.27 run menu-20261211-142806-87872cc4, lines 826–868, the low interval averaged 58.216 FPS and 93.665 APS with 39.219 APS at the 1% low. The nearby AOT sample ranked frame record head 0045CAB6 first, followed by projection 0040F825 and affine matrix 00410590. The neighboring recovery reported 25.731M ordered dot attempts and 112,059 source draw requests, compared with 34.883M and 262,284 near the low. CPU Vulkan encode/submit was 179.624 ms in the low report versus 159.861 ms in the recovery. Report windows are independent and include no GPU execution timings.
- In crates/rbo-runtime/src/machine.rs and crates/rbo-recomp/src/aot.rs, reuse the lookup of the first live record across the reviewed 0045CAB6/0045CAC9 blocks and reuse later live slot lookups. Keep ordered callbacks, guest flags, instruction counts, fallback and empty-slot scans. Guard the first branch with the exact existing block bytes and retain the complete scalar lowering.
- In crates/rbo-runtime/src/projection_stress.rs, compare registers, flags, PCs and steps for live slots and check empty, budget and invalid-memory fallback. 208 tests passed, 12 ignored. Five independent release benchmark runs, each with 11 alternating measured trials of 100,000 record heads per path, yielded medians of 44.96 and 16.41 ns per first live record. The benchmark includes the lookup and branch, without executing the callback. No game build produced. Retest actual FPS and APS after recompiling.

## 2026-12-11 - 298: Source vertex projection in the later Stage 6 capture

- In run menu-20261211-144416-84b46d84, the 10.001 s low window (line 849) recorded 55.394 FPS, 85.290 APS and 37.075 low APS. Nearby ordered dots rose from 34.883M in the preceding build's worst window to 49.679M in this capture. The new draw-record head was outside the top 16 sampled blocks at the low. Affine 00410590, projection 0040F825 and previously scalar projection 0040F74D were the three foremost samples. Independent reporter windows and variable combat workload prevent attributing the aggregate drop to one change.
- Measured pre-change idle traversal and the current entry point in crates/rbo-runtime/src/projection_stress.rs. Five release runs gave 39.64/38.47 ns for eight empty records and 95.31/94.06 ns for eight allocated but empty records. These fixtures did not reproduce a traversal regression. Retain the reviewed live and idle scan paths.
- In crates/rbo-recomp/src/aot.rs and crates/rbo-runtime/src/machine.rs reuse checked paired x87 arithmetic for 0040F74D before the original loop branch. Verify exact prefix hash and keep original fallback, preserve output order, x87 control and depth pop, and the carry from the last source ADD. Timed scalar/paired medians of 496.49/98.07 ns per vertex with input setup over five processes. 209 tests passed including 240 differential states. The existing emitted block has 21 instructions with the same signature and branch boundary. Selected executable hash unchanged and no game build produced. Gameplay impact remains unmeasured.

## 2026-12-11 - 299: Player launcher graphics dependency check

- scripts/rbo_launcher.ps1 checks the selected API's system DLLs before launching the x64 runtime, using Sysnative from 32-bit PowerShell. Missing files open a dialog with their names, API-specific instructions, and a link to Microsoft's official driver update instructions. No automatic install. This preflight checks system file presence, not GPU feature support.
- tests/test_portable_launcher.py passed synthetic packaging and update. The Portable template inherits the check. No game build produced or Portable update published.

## 2026-12-11 - 300: Ask before exporting characters to a new Portable

- In scripts/rbo_builder.ps1 prompt Yes, No or Cancel before creating a Portable, with No selected by default. Pass the choice through builder_job.ps1 and create_personal_build.ps1. In build_portable.py persist the opt-out across updates and preserve existing Portable saves. Older packages retain their previous default.
- tests/test_portable_launcher.py passed synthetic creation and update with both choices. No game build or Portable publication performed.

## 2026-12-11 - 301: Native registered messages and shared Stage 1 work

- Laptop-tester run-20261211-154215-1d4f9ac3 stopped at the title because live callback marshalling rejected registered message C126. In crates/rbo-host-win32/src/callback_probe.rs, unknown registered messages in live mode use the native default procedure with original arguments. Known mappings and strict non-live validation remain in place. A regression test covers an opaque registered payload and dispatch policy.
- Grouped the top-16 CPU samples by latest camera area in laptop runs run-20261211-152233-80a51714 (Vulkan) and run-20261211-153344-dc0d3230 (D3D11). Matrix and float conversion work recurred in areas 1, 2 and 4. Record traversal and input appeared prominently in 3, 5 and 6. In crates/rbo-runtime/src/machine.rs reuse a checked tag span and key table pointer within one binding scan, with per-entry fallback and live key reads. Preserve conversion flags with less redundant arithmetic at 0047010C. The attempted matrix validation change did not improve the repeated benchmark and was discarded.
- 304 library tests passed across runtime, numeric and Win32, including registered-message policy and input scan prefix tests. The Word scenario and gameplay APS require laptop validation after the next user build. Existing game build unchanged.

## 2026-12-11 - 302: Signed Portable launcher updates

- scripts/new_testing_patch.ps1, sync_portable_channel.ps1 and publish_testing_channel.ps1 publish a separately signed player UI alongside the core delta on the existing private Testing branch. Existing core-only clients keep their compatible manifest. Receipts include the UI hash so launcher-only changes can be published.
- scripts/github_testing.ps1 fetches the UI from the same pinned revision, uses the existing verifier and trust key, enforces the launcher sequence and updates the script and inventory. No launcher EXE, game assets or saves are transferred. scripts/enable_portable_launcher_updates.ps1 migrates existing enrolled clients once using two small scripts.
- tests/test_github_channel.ps1 and the local feed test passed two signed publications and installations, retained saves and verified the new UI inventory hash. Exercised the migration twice against a synthetic installed Portable. No remote publication, release or new game build.

## 2026-12-11 — On-demand guest memory growth

- Raised the guest memory mapping limit from 128 MiB to 2 GiB. The x86 allocator keeps its initial 64 MiB arena and maps additional arenas on demand while preserving freed-block quarantine and reuse.
- Updated `crates/rbo-runtime/src/machine.rs` and `crates/rbo-runtime/src/memory.rs`. The runtime suite passed with 182 tests and 13 ignored. The heap regression test covers growth, release, reuse and rejection of a request beyond the budget.
- Gameplay near the limit and host process RAM usage remain unmeasured. The runtime change will take effect with the next game build.

## 2026-12-11 — Graphics image budget

- Added a 512 MiB image allocation budget to Vulkan and Direct3D 11 in the renderer. The check covers tracked textures, color and depth targets, and presentation images before creation.
- Renderer cargo check passed. Driver allocations and physical VRAM residency remain outside this budget. Gameplay at the limit remains untested.

## 2026-12-11 — Versioned log folders

- Added the installed core version to new developer and portable session folder names in the two runners and their shared session helper.
- Verified PowerShell syntax and sample folder names for both runners, missing versions, and unsafe characters. No game run was needed for this check.

## 2026-12-11 — Stage 6 projection and stage initialization timing

- Reviewed the Stage 6 Area 4 interval with a 39.452 APS 1% low and the overlapping AOT samples. Moved the source projection depth pop into the checked paired x87 path and reused the validated record base during the initialization-heavy record scan in the runtime.
- Added per-initialization file, graphics, audio, other service and outside-service timings to the Win32 session metrics. Those buckets describe host service wall time and the remaining initialization interval.
- Runtime and Win32 library tests passed. The release fixture compared 500.26 ns scalar with 96.65 ns for paired source projection on this machine. This comparison does not measure the gain over the previous build or identify the slowest full-stage initialization subphase. No game build was created.

## 2026-12-11 — Process and graphics budgets

- Added a 6 GiB private commit limit for interactive Windows game sessions using a process memory job limit. The process budget module logs whether Windows accepted it and preserves startup when an enclosing job prevents assignment. The x86 guest mapping budget remains 2 GiB.
- Increased the Vulkan and Direct3D 11 tracked image budget to 1 GiB. Added process peak commit and working-set fields and a memory sample at gameplay initialization completion.
- The historical 3.52 GiB observation came from a Direct3D 11 session. The available counters cannot attribute the temporary allocation, so no speculative fix was applied. Win32 library tests passed (108 passed, 1 ignored). The job limit and historical spike remain unverified in live gameplay. No game build was generated.

## 2026-12-11 — Restore lower memory budgets

- Set the interactive Windows process commit limit to 2 GiB in process_budget.rs and the shared Vulkan and Direct3D 11 image budget to 512 MiB in the renderer crate.
- Host and renderer cargo check passed. No gameplay build or simulation changes were made.

## 2026-12-11 — Parallel host texture decoding and Vulkan frame preparation

- Split large host RGB-to-RGBA texture conversions into independent row ranges for Vulkan and Direct3D 11. This applies to upload preparation in vulkan_session.rs and keeps the guest resource decoder untouched.
- Overlapped large Vulkan vertex packing with pipeline and uniform preparation in renderer.rs. Both stages preserve the command order, and device submissions stay on the render thread. The worker is optional and the serial path handles small workloads or a failed thread start.
- Host and renderer library tests passed (152 passed, 1 ignored), including a padded, odd-sized texture and a large ordered batch. No gameplay executable was built and the frame-time and APS impact remain unmeasured.

## 2026-12-11 — Stage 6 Area 4 frame pacing follow-up

- The lowest ten-second slice of the 0.1.291 session reached 34.444 APS at the 1% low. The overlapping profile showed more source draws and recurring AOT projection and transform blocks. The log did not count render worker launches or identify per-frame wait sites.
- Restored single-pass Vulkan frame preparation in renderer.rs to avoid thread startup and a pre-scan during gameplay. Preserved parallel texture conversion used during stage loading.
- In machine.rs, propagated just the carry flag from the projection loop pointer increment because the following DEC replaces its other arithmetic flags. Extended the existing QPC frame trace to Stage 6 Area 4 in gameplay_metrics.rs.
- Runtime, Win32 and renderer tests passed, and gameplay metrics passed again after the trace selector change. No gameplay build was made. Load and frame-pacing changes still need a repeated run.

## 2026-12-11 — Tester shutdown and Direct3D 11 memory diagnosis

- Routed live power broadcasts to the native window procedure in callback_probe.rs. The existing live registered-message fallback covers Mambo's C16F in current source.
- In threads.rs, retain native handles until worker exit even after guest handle closure, make worker waits interruptible, and join workers during shutdown before cleaning up audio and taking exclusive ownership of the VM. Added a regression test for a blocked worker whose guest handle was already closed.
- Reviewed Añaña's Stage 5 Direct3D 11 session. The large private commit samples recur around scene initialization. Added DXGI local/nonlocal usage and budget plus process and renderer memory samples on the first successful presentation of a loaded scene. Historical measurements do not identify the allocation source.
- Win32 and renderer library tests passed (153 passed, 1 ignored). Live reproduction on testers' machines remains pending. No game build was generated.

## 2026-12-11 — Tester Git discovery

- Updated github_testing.ps1 to find Git for Windows in registered and standard install paths as well as PATH and the existing bundled fallback. The private SSH update channel still requires Git on the client.
- Verified script syntax and local Git discovery. No portable build or channel publication was performed.

## 2026-12-11 — Portable GitHub update client

- Package Git and its license under Updater/Git for GitHub-enrolled portables. The packager accepts an extracted MinGit distribution through RBO_PORTABLE_GIT_ROOT.
- Prefer the bundled client in the private SSH updater and preserve signed patch validation. Updated the portable readme and tester dialog.
- With Git removed from PATH, a temporary portable fixture selected its bundled client and initialized a bare repository. Existing portable copies need the new updater files once. No releases or repository access changes were made.

## 2026-12-11 — Desktop Builder Git discovery

- Resolve Git through the Builder PowerShell environment and pass the distribution root to build_portable.py. This avoids relying on Python to enumerate WindowsApps from the desktop Builder process.
- Created and verified the 0.1.292 Portable with Git absent from PATH, using the selected game build. Character export was skipped. No release was published.

## 2026-12-11 — Developer Portable update Git

- Developer Portable publishing now resolves Git from the verified Portable and scopes its environment changes to publication. Tester SSH keys and patch verification remain unchanged.
- Updated and verified the local 0.1.292 Portable without Git in PATH. Exercised the publishing preflight with the push stubbed out. No release was created and no files were pushed.

## 2026-12-11 — Builder action for an existing Portable

- When Create Portable build is selected for an existing package, rbo_builder.ps1 switches to Update Portable build and asks for a second click before starting publication. builder_job.ps1 also rejects the conflicting mode with a direct message before running the packager.
- Refreshed and verified the local 0.1.293 Portable using the selected build. Verified 471 package files and unchanged UserData hashes. Archived both update bases locally. No publication was performed.

### 2026-12-11 — Separate portable tester SSH identity
- scripts/build_portable.py validates an optional ignored .updates/testing/shared_ed25519 against the designated tester public key before packaging. Keep this key read-only and restricted to the updates repository. Anyone holding the package can extract it. Revocation affects every shared copy.
- scripts/github_testing.ps1 and scripts/tester_dialog.ps1 use an ACL-protected local copy separate from the developer and per-device identities. Legacy packages retain enrollment.
- Checked mismatch rejection, synthetic matching key validation and two local identity loads with a disposable Ed25519 pair. The requested private counterpart was unavailable. No live GitHub authentication, packaging or publication.

### 2026-12-11 — One-click GitHub updates
- scripts/tester_dialog.ps1 starts the existing async update on opening, with retry and no SSH key UI. scripts/github_testing.ps1 uses provisioned or existing identities only. scripts/build_portable.py updates package instructions.
- Parsed both scripts and refreshed local Portable 0.1.2931 with the same runtime. Verification passed for 471 files. Shared private key still absent. No publication or visual test.

### 2026-12-11 — GitHub updater status visibility
- scripts/tester_dialog.ps1 separates the heading and status by 10 logical pixels to prevent clipping. The retry button remains below the status.
- Parsed the script, refreshed and verified the local Portable and compared script hashes. Visual confirmation remains manual.

### 2026-12-11 — Require shared tester enrollment
- scripts/builder_job.ps1 checks the GitHub channel and shared key before portable jobs. scripts/build_portable.py rejects missing shared credentials for GitHub packages. Development-only jobs are unaffected.
- Checked PowerShell syntax and Python missing-key rejection. No builds or publication. The developer must provision the tester private counterpart once.

### 2026-12-11 — Confirm before downloading updates
- scripts/github_testing.ps1 fetches metadata using a partial Git fetch. scripts/tester_update.ps1 checks the signed version and waits for consent. scripts/tester_dialog.ps1 prompts and reports check/download failures.
- Parsed scripts, checked numeric version order and cancellation, verified live signed GitHub metadata for 0.1.2931 with installation declined. No build, installation or visual test.

### 2026-12-11 — New shared tester identity
- Generated a dedicated Ed25519 pair under ignored .updates/testing and updated the public key pins in scripts/build_portable.py and scripts/github_testing.ps1. Developer credentials unchanged.
- Verified Builder key matching, PowerShell parsing and Git exclusions. Read-only registration on the updates repository is pending. No build or publication.

### 2026-12-11 — Private updater migration from Builder
- scripts/rbo_builder.ps1 and scripts/builder_job.ps1 add Create Updater Patch, isolated from game builds and publication. scripts/create_updater_patch.py packages current updater scripts, existing updater executable, shared tester identity, channel policy and public verification key. Optional Git comes from the inventoried developer Portable.
- scripts/install_updater_patch.ps1 validates hashes and base, takes the session lock and updates only updater and launcher files plus their inventory with rollback. Extract separately and run Actualizar-Launcher.cmd with the launcher closed. Keep the ZIP and extracted directory private.
- Builder dependency and syntax checks passed. Synthetic migration rejected a missing Git runtime and passed two installs preserving a mock save and version. No actual ZIP, build, publication, UI run or migration of a real Portable.

### 2026-12-11 — View Ranking persistence and diagnostics
- scripts/run_current_test.ps1 and scripts/ranking_profile.ps1 recover the latest normally completed base ranking on first use, then persist an independent development profile on clean exits only. Validate size and header, skip identical snapshots and retain a previous copy. No automatic merging or transfer to testers.
- crates/rbo-host-win32/src/ranking.rs avoids rewriting unchanged rankings and syncs a sibling temporary file before replacement. Added a regression test for read-only close and blocked staging. session_metrics.rs labels scene 3 as view_ranking.
- Verified recovery from 0.1.291 with a temporary profile, unchanged timestamp, incomplete seed rejection and SHA-256 equality. Historical faults 00451440 and 00452010 already have source intervals in the current title-frame profile. No build or game run. Rust tests, navigation, record replay and return to title still require validation.

### 2026-12-11 — View Ranking / Character Stats portrait lookup
- Both 0.1.295 sessions entered scene 10. The 21:09 run stopped at wsprintfA caller 0044EE6A with swordman_m. The 21:10 run returned to title and exited normally. Corrected the scene label in session_metrics.rs.
- services.rs recognizes the exact portrait template with bounded input, destination and overlap checks. Added regression coverage for all 14 original names, output length, terminator, cdecl and invalid inputs.
- Compared the logged template and all names against the original table read-only. Rust parsing and diff checks passed. No build, compiled tests or live validation.

### 2026-12-11 — View Ranking top replay and preview
- The 0.1.296 failure at 0042350D came from 004308F0 via 00433B60. The next export calls 00434980 for TARankingTop.sim. Reviewed SaveData references and the original writers read-only. AreaRecordTime and SystemData write calls are in general shutdown, outside this export.
- crates/rbo-runtime/src/replay_saves.rs accepts exactly TARankingTop.sav and TARankingTop.sim through the existing bounded local replay service. Added CreateFileA contract tests in services.rs and a local round-trip test in crates/rbo-host-win32/src/replay_saves.rs.
- scripts/replay_profile.py and character_profile.py preserve both verified revisions under a separate index. run_current_test.ps1 skips publishing the pair after abnormal exit. portable_runner.ps1 backs up the preview alongside the existing save under UserData.
- Temporary profile CLI tests with copied replay data passed restore, replacement, missing preview, interrupted session, corruption and isolation from numbered slot exports. PowerShell and Rust parsing and diff checks passed. No builds, Rust test execution, portable refresh or gameplay validation.

### 2026-12-12 — Loading work and ranking replay measurements
- Baseline 0.1.297 Vulkan 1280x960: normal exit, both top files matched the profile by SHA-256. Two replay launches returned to View Ranking. Title to tavern took 4804.634 ms (2877.617 graphics services), stage select to Stage 1 took 6220.291 ms (4831.861 graphics services). A 1457.734 ms tavern presentation gap has no confirmed UI action. Ranking replay launches averaged 6173.916 ms. Stage 1 area 4 low APS was 55.238, worst full window 47.091.
- vulkan_session.rs delays empty texture uploads until needed, specializes the six reviewed formats and reuses CPU pixel storage. renderer.rs reuses matching Vulkan images only with exclusive ownership. memory.rs initializes mapped data before zeroing the tail. No gameplay or original asset changes.
- callback_probe.rs and session_metrics.rs add texture service timing for initialization and tavern gaps. aot.rs observes the checked 00439756 ranking call. Separate ranking-origin replays from normal area samples, and add bounded Stage 1 area 4 traces in gameplay_metrics.rs. summarize_performance.py and tests/unit/test_performance_summary.py include initialization, texture timings and slowest full intervals.
- Nine Python summary tests passed. Reprocessed the baseline in memory with zero invalid records. Independent formula checks covered all 16-bit values and 32-bit channel sweeps. Rust syntax checked only. No build, live performance claim or visual validation.

### 2026-12-12 — Stage 1 loading and projection follow-up
- Compared two Vulkan 1280x960 sessions labeled 0.1.297 (executable SHA-256 prefixes 17725e1c and f042ff06). Title to tavern 4804.634 to 2714.705 ms, tavern to stage select 63.425 to 39.582 ms, stage select to gameplay 6220.291 to 2658.319 ms. The separate tavern stall (1457.734 to 596.738 ms) cannot be assigned to a particular character action.
- Area 4 low FPS/APS 50.373/55.238 to 47.746/72.033 over different durations. The worst current full window had 37 single-update frames of 601 and sampled blocks including 0040F825 and 00410590. Only the latest run has frame traces here. These samples do not isolate a single cause.
- crates/rbo-host-win32/src/vulkan_session.rs coalesces consecutive pre-residency texture edits until surface switch, scene boundary or first bind. Preserve each validated CPU shadow, immediate resident updates and 2048x1024 recognition. Extended the lock test for repeated edits and release. crates/rbo-numeric-x87/src/lib.rs avoids clearing unused temporary x87 save storage in paired projections, offsets and matrix rows. Save/restore and arithmetic instructions unchanged.
- Nine Python performance summary tests passed and rustfmt parsed both files. No build, Rust test execution or game launch. Repeat the same route to measure the new changes and check textures and first-frame pacing.

### 2026-12-12 — Texture shadow indexing and keyboard scan
- Compared Vulkan 1280x960 runs 0.1.297 (f042ff06) and 0.1.298 (07bf6228). Title to tavern 2714.705 to 2150.420 ms, internal tavern presentation gap 596.738 to 436.437 ms, tavern to stage select 39.582 to 39.392 ms, stage select to Stage 1 2658.319 to 2080.080 ms. The internal gap does not identify the character action.
- Area 4 low FPS/APS 47.746/72.033 to 48.501/79.266. Single-update frames 47/5137 to 22/3631. Areas 1-3 regressed in both lows. Worst full Area 4 window 61.033 low APS. Sampled 00437162 is a repeated input scan, not proof of the sole cause.
- crates/rbo-runtime/src/memory.rs inserts into sorted mappings, looks up the texture shadow by binary search and rebuilds only the affected page index suffix for its lifetime. Added full-index equivalence tests. crates/rbo-runtime/src/machine.rs borrows the checked keyboard state span only within one inactive scan with a per-key fallback. Added pressed-key and fragmented table coverage.
- Nine Python summary tests passed. Independent randomized indexing model matched full reconstruction for 4000 operations. Both Rust files parsed with rustfmt. Rust tests and actual timing remain pending. No build or game launch. Repeat the same route with logging enabled.

### 2026-12-12 — Stage 1 texture verification and matrix guards
- Compared Vulkan 1280x960 0.1.298 (07bf6228) with 0.1.2981 (4f7d741d, normal exit). Title to tavern 2150.420 to 2210.868 ms, tavern gap 436.437 to 415.580 ms, tavern to stage select 39.392 to 45.284 ms, Stage 1 load 2080.080 to 1968.177 ms. Tavern graphics work fell but file services and time outside services rose.
- Area 4 low FPS/APS 48.501/79.266 to 47.091/61.136. Single-update frames 22/3631 to 62/3501, with 57 in the fourth 600-frame window. The worst interval reached 51.878 low APS. Nearby CPU samples include 00410590 and 004101D0. Sampling does not establish the cause of the regression.
- crates/rbo-runtime/src/memory.rs and services.rs plus crates/rbo-host-win32/src/vulkan_session.rs share the computed SHA-256 for a live texture lock. Invalidate on mutable spans, bulk writes, mapping and removal. Keep length, readback and digest checks. Added mutation and remapping tests. crates/rbo-numeric-x87/src/lib.rs reduces matrix operand and index checks without reordering numeric operations. Added guard tests.
- Nine Python summary tests passed. Independent checks covered 65536 index pairs and 1536 operand boundary cases. Rust syntax and diff checks passed. No compilation, Rust test execution or game launch. Measure next run for load duration and combat pacing, including possible write-path overhead.

### 2026-12-12 — Laptop Stage 1 profiling and legacy portable log names
- Laptop-tester 01:22:30 and 01:26:53 used the same 0.1.2982 runtime (8f02dd8e), settings and D3D11 1280x960, both normal exits. Stage 1 took 6072.578/6377.936 ms; outside measured services 5605.764/5968.877 ms. Area 4 low FPS/APS 35.317/35.592 and 31.175/31.254. Desktop reference 0.1.2981 Vulkan differs in hardware, version and backend. The laptop has no per-frame trace for this fight.
- Repeated slow intervals put 00410590, 00410430 and 004101D0 among the leading sampled blocks. crates/rbo-runtime/src/machine.rs shares the checked affine input path, skips decoding padding and reduces plan guards. Inlined plan handling through crates/rbo-runtime/src/x87.rs and crates/rbo-numeric-x87/src/lib.rs to expose fixed operands to the compiler. Numeric order unchanged.
- scripts/build_portable.py includes a compatibility hook in the portable UI for older runners that still emit unversioned run folders. Uses the current session manifest version and updates last-result.path on exit. No installed files changed.
- Parsed the generated UI and exercised its isolated helper under Windows PowerShell on synthetic data (old-session guard, version insertion, pointer, idempotence). Nine Python summary tests, 256 operand indices and 1000 padding comparisons passed. Rust syntax and diff checks passed. No build, publication or game launch. Repeat on the same laptop to measure impact.

### 2026-12-12 — Separate Stage 1 initialization from gameplay profiling
- Laptop-tester 0.1.2982 runs 01:22 and 01:26 left 5605.764/5968.877 ms outside timed services. Request construction computes SHA-256 before suspension for 9181 texture unlocks per run. The rolling ten-second samples include 00412531 but overlap other scenes and exclude request construction. Neither cost can be assigned an exact share retroactively.
- crates/rbo-runtime/src/memory.rs reuses SHA-256 chaining state only after exact comparison of consecutive 8 KiB blocks, retaining up to 512 KiB of previous pixels plus state. Added whole-digest equivalence cases. machine.rs reads the validated 00412531 frame once and keeps source channel tables, aliases, permissions and the scalar tail intact.
- crates/rbo-runtime/src/profiling.rs, machine.rs and crates/rbo-host-win32/src/callback_probe.rs add init_blocks, init_sha256 and init_driver scoped to the outer INIT/INITIALIZED checkpoints. Hash time is included in execution, not additive. Yields are timed separately. Counts and sampled block durations are diagnostic, not exclusive elapsed time.
- Independent models matched 960 full SHA-256 references and 1000 stack layouts. Nine Python summary tests, Rust parsing and diff checks passed. No build, Rust test execution or game launch. Compare next laptop log for actual prefix reuse, hashing cost, execution and yield times, and any timing overhead.

### 2026-12-12 — Laptop 0.1.2983 package and Stage 1 pixel conversion
- All three D3D11 1280x960 sessions had the same 8f02dd8e runtime as 0.1.2982. The 01:44 portable job used the 01:18 development selection. No isolated init profiles were available. Stage 1 loads were 5726.817, 5753.860, 6745.734 and 6997.660 ms (last log has two). The unclassified portion was 93.89% of total initialization. Nearby rolling samples repeatedly show 00412531, without isolating its share.
- crates/rbo-runtime/src/channel_table.rs batches the checked scalar pixel argument stores and final table lookup/store. crates/rbo-recomp/src/aot.rs emits the two paths under reviewed byte checks, retaining the original call and scalar fallback. Added tests for registers, stack, branch, pixel output and budget. scripts/rbo_builder.ps1 clarifies that portable updates use the selected executable.
- Rust and PowerShell parsing, diff checks and nine Python summary tests passed. Independent checks matched 5000 randomized argument and pixel cases and the generated block instruction counts. No build, Rust test run, game launch or publication. Next measurement requires a freshly compiled development executable followed by a portable update with a newer version.

### 2026-12-12 — Laptop 0.1.2984: live texture verification
- Laptop-tester 02:14:59 D3D11 1280x960 exited normally. Runtime c570f423 matches both selected and portable executables, replacing 8f02dd8e. One Stage 1 load took 3548.884 ms versus 6306.018 ms across four previous loads. SHA-256 took 2443.071 of 3544.367 ms initialization (9181 requests); tavern 1570.520 of 2630.561 ms.
- crates/rbo-runtime/src/memory.rs, services.rs and machine.rs support a temporary exact byte snapshot of an explicitly marked local lock, redacted from debug and excluded from serialization. crates/rbo-host-win32/src/vulkan_session.rs and callback_probe.rs route and verify this request only for live modern textures up to 1 MiB. Keep ownership, size and complete byte comparisons. Readbacks, landscape recognition, large textures, legacy and reference paths retain hashes. Added init_texture_snapshot copy timing; comparison time is included in unlock services.
- Added Rust test for changes at first, middle and last byte, recovery and stale unlock. Nine Python summary tests passed; rustfmt parsed all five files and diff checks passed. No Rust compilation, test execution, launch or publication. Compare next laptop run for copy/verification time, retained hashes, total loads and visual results.

### 2026-12-12 — Laptop 0.1.2985 loading and Stage 1 Area 4
- Compared D3D11 1280x960 runs at 02:35 and 02:40 (3de607b6) with 0.1.2984 (c570f423). Title to tavern fell from 2698.668 to 1068.442/1222.796 ms. The matching 49-create, 2319-lock character frame gap fell from 742.214 to 161.838/206.372 ms. This proxy excludes menu navigation but lacks explicit confirmation and ready events. Stage 1 fell from 3548.884 to 1177.282/1438.718 ms. Hash time fell from 2443.071 to 15.746/21.111 ms.
- Extended reviewed row conversion for constant RGB and indexed color with explicit alpha in crates/rbo-runtime/src/machine.rs and channel_table.rs. Retained scalar tail and checked fallbacks. Added byte guard in crates/rbo-recomp/src/aot.rs. Added tavern texture-to-present timing independent of the 100 ms threshold in crates/rbo-host-win32/src/callback_probe.rs and session_metrics.rs.
- The longer session reached Area 5. Area 4 averaged 54.264 FPS and 80.989 APS with both lows at 30.709. Nearby CPU profiles highlighted 004101D0 and 00410590. Grouped successful diagnostic counts per matrix in machine.rs and crates/rbo-runtime/src/profiling.rs without changing math. No equivalent Area 4 baseline or measured speedup for this change.
- Rustfmt parsed six files. Nine Python summary tests passed. Checked image digest, dispatch targets, instruction counts and 1000 randomized rows in an independent model. Added Rust tests for alpha, fallback and profiler counts. No compilation, Rust test execution, launch or publication. Next compare the same three loads, transparency and full Area 4 on the laptop after a manual rebuild.

### 2026-12-12 — Gameplay APS and ordered matrix operations
- Focus on gameplay stability. Laptop 0.1.2985 Stage 1 Area 4 recorded 30.709 APS global 1% low and 22.237 in a slow window. Nearby samples include 004101D0 and 00410590. Temperature and CPU frequency were not measured, so the profile does not isolate thermal effects.
- crates/rbo-recomp/src/aot.rs emits local fixed operand plans for the checked 004101D0, 00410590 and 00410430 routines. crates/rbo-runtime/src/machine.rs and x87.rs forward the plans. crates/rbo-numeric-x87/src/lib.rs uses direct literal displacements into the checked local inputs on x86-64, avoiding 512 or 216 bytes of expanded operand pairs per matrix. Kept the ordered arithmetic, virtual status, dynamic path and guest fallbacks. No changes to loading, simulation cadence or rendering.
- Rustfmt parsed the four sources. An independent check using all three selected local plans and 1000 random input arrays per plan matched ordered input words. Added Rust tests for direct versus gathered result bits and status under different precision, rounding and sticky flags. No compilation, Rust test run or game launch. Performance is unmeasured. Next compare full Area 4 sessions on each machine separately, recording thermal conditions where available.

### 2026-12-12 — Desktop 0.1.2986 Stage 8 gameplay
- Local 03:09:08 Vulkan RTX 3050 session ended normally. Across 482.523 measured seconds, 28947 presents and 57617 updates gave 59.991 FPS and 119.408 APS. Area APS lows in order were 57.475, 65.192, 79.912, 60.437, 82.157, 78.712, 61.080 and 92.741. Area 2 had 35 one-update and 2377 two-update intervals. Recomputing the slowest 25 rates reproduced 46.137 FPS and 65.192 APS.
- Repeated sampled CPU blocks in Stage 8 included 0045CAB6, 00437162 and 0045F936. In crates/rbo-runtime/src/machine.rs grouped adjacent record and keyboard reads, retaining per-access paths for fragmented mappings. In that file and crates/rbo-recomp/src/aot.rs added byte-guarded timer argument and entry batches at 0045F936 and 0045F9C0. Actual clock reads, comparisons, branches and update cadence are preserved. crates/rbo-host-win32/src/gameplay_metrics.rs now counts intervals with zero, one, two and three or more updates per area without expanding frame tracing.
- Rustfmt parsed all three files. Diff checks and nine Python summary tests passed. 1000 randomized local x86 emulations matched an independent timer model for register, stack, clock and branch effects. Added Rust tests for these paths, fallback cases, split key codes and update bins. No compilation, Rust tests or game launch. Sampling cannot attribute individual slow frames to these blocks. Repeat Stage 8 on the same PC and compare areas 1, 2, 4 and 7.

### 2026-12-12 — Laptop gameplay projection and angle setup
- Laptop 0.1.2987 Direct3D 11, Stage 4 Area 5 averaged 59.524 APS with 31.700 APS low. Stage 5 Area 2 reached 25.605 APS low. Slow windows repeatedly sampled 0040F825 and 004109E0. Samples identify candidates, not exclusive causes or measured savings.
- crates/rbo-recomp/src/aot.rs checks source signatures for both prefixes. crates/rbo-runtime/src/machine.rs and x87.rs share the checked projection inputs and keep the binary32 intermediate local, preserving the depth pop, x87 flags, operand order and guest budget. Exact signed zero stores bypass general conversion. crates/rbo-runtime/src/rotation.rs reuses up to 32 rotation results per machine keyed by exact angles, scale, control and status. Destination, residual stack, matrix writes and affine call are retained. Original paths remain available for rejected guards.
- Added differential and fallback tests in crates/rbo-runtime/src/projection_stress.rs, rotation.rs and x87.rs. Rustfmt parsed all five sources, tracked diff checks and nine Python summary tests passed. Verified both signatures and compared isolated x86 emulation with independent models for 500 rotation setups and 1000 projection cases with power-of-two divisors. These checks did not execute the new Rust paths. No compilation or launch. Regenerate AOT in the next manual dev build. Compare laptop 4-5, 5-2 and 5-4 using the same settings and verify animation and projection visually.

### 2026-12-12 — Seven gameplay hotspots from Laptop-tester 0.1.2987
- crates/rbo-numeric-x87/src/lib.rs and crates/rbo-runtime/src/x87.rs share x87 setup within 0040F825 projection/translation and 0040F7B5 vertex/depth calculations. Keep binary32 intermediate stores and extended depth comparison. At 004101D0, a compile-time operand check and exact affine column guards permit three known +0 results outside round-down. Preserve the final C1-producing store.
- crates/rbo-runtime/src/rotation.rs keys 004109E0 by angles, scale and control, merging the generated condition flags and sticky exceptions with live guest status. 004108CD batches the forward 16-word copy and stack preparation. crates/rbo-runtime/src/machine.rs groups 00410430 padded row copies and 0047010C stack/return handling. crates/rbo-recomp/src/aot.rs guards the reviewed ranges. Added coverage in rotation.rs, crates/rbo-runtime/src/projection_stress.rs and numeric tests.
- Offline type checks and 217 library tests passed (13 ignored). The nine Python summary tests passed. Verified 300 affine copies and 300 rotation preparations via local x86 emulation. Isolated optimized CPU test harness, nine batches of 100000 calls per measurement. Projection took 96–99 vs 78–80 ns, vertex 90–94 vs 69–70 ns. Eligible affine 4x4 took 28–29 vs 27 ns (two comparisons in opposite orders). Synthetic medians on the desktop are not gameplay gains. Temporary harness removed automatically.
- No game executable, Portable or release generated. Recompile the development AOT before the next manual run. Check laptop Stage 4 Area 5 and Stage 5 Areas 2 and 4 for presentation, mean rates and 1% lows.

## 2026-12-12 — Gameplay fixed timestep

- Reviewed the original counter gates. The QPC path advances one period and rebases to the current sample when more than another interval remains. The multimedia timer has a similar late reset.
- crates/rbo-recomp/src/aot.rs verifies the base wrapper and scene-zero dispatch hashes and inserts a gate at 0043253A. crates/rbo-runtime/src/machine.rs owns the per-machine state in the new crates/rbo-runtime/src/fixed_step.rs.
- Gameplay and demonstration share the pause-adjusted input sample for 120 Hz input and simulation and 60 Hz drawing. Retain fractional counter units, coalesce missed draws, cap debt at nine whole steps and permit a due draw after eight steps or earlier under sustained overload. Rebase on gaps above 250 ms. Keep other scenes, explicit transition draws, nonstandard rates and legacy clock fallback on original timing.
- Verified image hashes and call targets, offline runtime and recomp type checks, runtime suite (203 passed, 13 ignored), then all four focused tests including a new display deadline test. Synthetic clock tests cover 15–144 Hz polling and overload. No game build or run. Recompile development AOT and validate timing, inputs, focus, replay sync and Stage 6 Area 4 lows in gameplay.

## 2026-12-12 — Correct QPC units and uncap scene-zero presentation

- crates/rbo-runtime/src/machine.rs caches the successful QueryPerformanceFrequency reply. crates/rbo-runtime/src/fixed_step.rs uses this full denominator instead of the truncated 0045F7A8 timer period. Retain 120 Hz input and logic, bounded catch-up and focus suspension. Permit presentation without a step and remove the 60 Hz software gate in gameplay and demonstrations. No interpolation.
- Record cumulative fixed_step diagnostics every ten source seconds and on scene exit. pending is outstanding whole steps after servicing a tick, peak_pending is the high-water mark, recovered counts retired debt and discarded includes gap_discarded and abandoned debt. crates/rbo-host-win32/src/callback_probe.rs flushes the last scene before diagnostics close.
- Offline host check passed. Runtime library tests passed (205 passed, 13 ignored), including simulated 15–240 Hz, a service-reply fixture with a separate timer period, backlog recovery and clock gaps. No game build or live run. Verify actual rates and rendering side effects in gameplay. Existing per-present low APS may include legitimate zero-update frames at high FPS.

## 2026-12-12 — Update interval lows and Stage 6 Area 4 vertex offsets

- crates/rbo-recomp/src/aot.rs and crates/rbo-runtime/src/machine.rs timestamp original gated logic calls in live diagnostics. crates/rbo-host-win32/src/callback_probe.rs consumes timestamps at the next main drive suspension. session_metrics.rs and gameplay_metrics.rs in the same directory now compute the slowest 1% mean from consecutive update intervals (aps_basis=update_interval), excluding boundary gaps. Keep throughput, frame traces and FPS independent. Per-update jitter includes delayed calls even if catch-up preserves average throughput.
- The 13:48 PC trace showed recurring 0044690B samples during combat. The generator checks the nine-instruction loop digest. Machine and crates/rbo-runtime/src/x87.rs reuse a bounded paired x87 kernel with scalar fallback, preserving stores, branch, flags and budget. Checked the selected image digest and instruction count.
- Offline runtime suite 206 passed, 14 ignored. Host metrics and low-rate tests 16 passed, Python summary tests 9 passed, host and recompiler checks passed. Explicit isolated optimized library benchmark (three runs per path, 200000 vertices each) median 100.88 to 47.66 ns per vertex including fixture writes. No gameplay speedup inferred. No game or Portable built. Recompile dev AOT before testing in Stage 6 Area 4. Older per-present APS lows are not comparable.

## 2026-12-12 — Scene-wide fixed timestep and system-managed memory

- crates/rbo-runtime/src/fixed_step.rs and crates/rbo-recomp/src/aot.rs cover the 24 verified timer return sites in scenes 0, 2, 3, 4, 6, 7, 10 and 11. Keep scene 8 logos and scene 9 opening on source timing. Reset on scene changes, preserve transition draws and log scene IDs. The standard 120 Hz QPC path uses uncapped drawing. Legacy clock and nonstandard speed fallback remain.
- Removed the Windows private commit job (rbo-host-win32 Cargo.toml, src/lib.rs, callback_probe.rs and removed process_budget.rs), artificial guest aggregate byte ceiling (rbo-runtime memory.rs and machine.rs), and image quota scans (rbo-render-vulkan lib.rs, renderer.rs, d3d11/mod.rs). Retain x86 address checks, page-index tags, texture validation and device limits.
- Host session_metrics.rs, gameplay_metrics.rs and low_rate.rs record low_1pct_fps_ge_100 and frames_at_or_below_60fps. Reference PC goal is at least 100 FPS at the 1% low with 120 APS. Tester goal is zero frames at or below 60 FPS. Previous PC Stage 6 Area 4 trace recorded 364 such frames out of 17715.
- Verified the source dispatch digest and timer call addresses. Offline checks passed for the host and recompiler. Passed 206 runtime tests (14 ignored) plus the new memory accounting test, 17 host metric tests, 43 renderer tests and 9 Python summary tests. No game build or live measurements. Recompile the dev AOT and validate timing and memory on PC and tester devices.

## 2026-12-12 — Stage 7 missing target and combat dispatch

- Registered the missing 004342A0 interval in crates/rbo-recomp/src/start_scene_ranges.rs. The original increment and tail jump to 004341F0 now lower through the normal generator.
- crates/rbo-recomp/src/aot.rs links 31 same-function edges in the 0043BE90 list scan, 00428AA0 and 00427B60 dispatch paths and 0040F7A0 vertex transform. The scan loops without recursion. Indirect destinations, the destroyed-context check and source ticks remain intact. Outlined scalar fallbacks for matrix, projection, depth and conversion kernels.
- crates/rbo-runtime/src/machine.rs preserves action limits, stops and checkpoints on linked jumps and packs adjacent conversion frame stores. Profiling now attributes a linked chain to the entry dispatch.
- Offline library suites passed (208 runtime, 17 numeric, 9 recompiler). The separate reviewed_dispatch_paths test passed syntax and metadata-only type checks for nine generated routines against the read-only reference. No game build or gameplay test. Recompile locally, verify Stage 7 Area 9 and compare Stage 6 Area 4 frame and update lows on the same hardware.

## 2026-12-12 — Private repository refresh

Updated README.md, AGENTS.md, CHANGELOG.md, compatibility, research, decision and development documentation. English summaries link to the original records. Preserved checkpoint scores. Verified private visibility and inspected tracked paths. View Ranking and replay checks remain pending. No release or game build was created.

## 2026-12-12 — Stage 7 coverage and combat CPU paths

- Confirmed the failing 0.2.0 executable lacks 004342A0. The source already registers that interval. Added source signature and caller checks in crates/rbo-recomp/src/aot.rs and a nonblocking stale-package warning in scripts/build_portable.py.
- Linked angle normalization and vertex loop continuations. Added checked matrix template copy and rotation completion in crates/rbo-runtime/src/rotation.rs. In crates/rbo-runtime/src/machine.rs, combined matrix arguments and return reads and simplified x87 conversion flags. Retained scalar fallbacks and slice boundaries.
- Passed 210 runtime, 17 numeric and 9 recompiler unit tests plus a separate reference code generation and metadata check. Checked the warning against the old manifest and an in-memory corrected list. No new game build. Retest Stage 7 Area 10 and compare Area 7 lows on the affected laptop after recompilation.

## 2026-12-12 — Gallery refresh and startup checks

- README.md and docs/media now show the supplied 1080p gallery and leave language and contributor statistics to GitHub.
- scripts/run_current_test.ps1 and scripts/verify_opening.py reuse the original movie digest within a launch and cache the prepared AVI check against file identity, timestamps, size and expected digest. Executable checks remain unchanged.
- scripts/session_process.ps1 and scripts/portable_runner.ps1 collect hardware diagnostics concurrently with the process. Verified redirected output, successful exit and the hardware report with a synthetic Windows PowerShell session.
- Local prepared video check including interpreter startup measured 1833 ms on first verification and 82 ms on repeat. A same-size edit with restored modification time was rejected. README media links checked. End-to-end startup remains unmeasured.

## 2026-12-12 — Development launcher startup and first-frame timing

- The development runner prepares controls and profiles in one hidden Python process while copying and verifying ranking data. It waits for the worker before launch and before releasing the session lock. Up to four workers write independent gallery session copies. History selection, backups, checksums and durable writes remain in place.
- With logging enabled, startup-timing.json separates launcher preparation and the remaining wait. Native startup metrics measure graphics adapter initialization and elapsed session time through the first scene presentation. These intervals overlap.
- Local isolated comparison with copied profiles, existing history and ranking copy plus both SHA-256 checks measured 1324/1275/1448 ms before and 640/668/941 ms after. All 39 session output hashes matched. Six profile tests passed and Windows PowerShell parsed the runner. No game build or live launch. Full click-to-visible timing and portable performance remain unverified.

## 2026-12-13 — Development launcher exit code 1

- Restored the UTF-8 header of scripts/run_current_test.ps1. Its corrupted prefix prevented Windows PowerShell from binding SettingsFile before diagnostics started. Added a parameter-block regression check to scripts/rbo_launcher.ps1 -ValidateOnly.
- Windows PowerShell recognized SettingsFile after the fix and launcher validation passed. An isolated preflight using the selected 0.2.12 manifest and copied profiles reached the launch boundary with exit code 0 using the standard Windows PowerShell module path. An initial Python-spawned test lacked Get-FileHash on its inherited module path. No build, game execution or gameplay validation.

## 2026-12-13 — First presentation and ranking reads

- The 0.2.12 development session at 00:02:43 recorded 1173 ms in the runner and 5132.996 ms from native session start to the first presentation. The latter includes 5067.762 ms before scene initialization, including 181.572 ms in renderer setup. Presentation does not prove visibility during a fade.
- scripts/prepare_session.py overlaps independent character, gallery and replay groups. Three isolated comparisons per variant (copied profiles, actual read-only history, ranking copy and checks) measured median 599 vs 508 ms with 39 matching output hashes. Six profile tests passed. Windows PowerShell preflight reached the launch boundary in 920 ms using isolated profiles.
- crates/rbo-host-win32/src/ranking.rs now retains a read-only handle and reads requested ranges until the first edit. Valid startup at 00430E70 requests only 2788 of 146696852 bytes. A separate warm Python I/O comparison measured median 50.315 vs 0.247 ms with identical index bytes. This is not a measurement of the new native runtime. Added a first-edit preservation test.
- crates/rbo-host-win32/src/callback_probe.rs and crates/rbo-runtime/src/profiling.rs separate pre-scene guest, yield and host-service timings and snapshot sampled blocks. The main pre-scene delay still needs attribution. Diff checks passed. Rustfmt was unavailable. No compilation, native tests or game launch performed.

## 2026-12-13 — Experimental in-game Settings menu

- The live title now inserts Settings between View Ranking and Exit. Confirm opens a page with Back to Title as its sole action. It returns to the title with Settings selected. The title's attract timer is held while the page is open.
- crates/rbo-runtime/src/title_settings.rs adds the labels to the existing title text texture through the original font rasterizer. It reuses the current title background, selection tint, input handling and confirmation sound.
- crates/rbo-recomp/src/aot.rs checks the five reviewed source routines before emitting the title hooks. The original executable and assets are read-only inputs.
- Cargo check passed for rbo-runtime and rbo-recomp. Focused tests passed for cursor order, entering and leaving the page, and emission of hooks and branch targets against the reference executable. The game executable was not rebuilt or run. Visual validation remains pending.

## 2026-12-13 — Black screen in the Settings title build

- The 0.2.2 session at 14:05:14 initialized the title twice without reaching a successful title presentation. The demonstration between those attempts was presented and the session exited normally.
- The extra Settings label reused the footer drawing instructions with the wrong guest stack depth. The shared cleanup removed two arguments from the earlier background draw on both passes. crates/rbo-runtime/src/title_settings.rs now reserves those eight bytes before reentering the footer draw so that the second pass preserves the original stack layout.
- The focused runtime test passed with a regression assertion for both cleanup passes. Diff validation passed. No game build was generated. The title still needs visual validation after rebuilding.

## 2026-12-13 — Settings title label styling

- The Settings label now uses a bilingual layout with the existing game font and the same fourth-row spacing as the title menu. The Settings and Back to Title labels are drawn with condensed italic lettering, a dark navy outline, and the title selection fade.
- The focused runtime test verifies that all outline and fill passes restore the original guest stack, and that cursor and confirmation behavior still work. No game build was generated. The artwork match remains subject to visual validation.

## 2026-12-13 — Precomposed Settings label sprites

- The original font rasterizer supplies glyphs during title initialization. Reviewed hook 0040EC1B shades each new label and bakes its navy outline into the existing alpha-capable title texture before the original Unlock. The version row and texture padding remain intact.
- Settings and Back to Title now issue one textured quad each. The previous multiple draw passes for the outline were removed. The labels retain bilingual layout, condensed dimensions, italic slant and title selection tint.
- Runtime tests passed for pixel output, transparency, pitch padding and menu navigation. The source verification test checks the raster hook and its title callers. No game build was generated. Exact visual matching is pending an in-game comparison.

## 2026-12-13 — Settings proportions against View Ranking

- Adjusted the precomposed Settings sprite using the supplied title screenshot. Its English portion now uses three quarters of the glyph row height and shares the Japanese label baseline. Reduced horizontal scale and slant. Rounded the two-pixel outline and shifted the colors toward the title's blue and white palette.
- The same English styling applies to Back to Title. Runtime sprite and navigation tests passed. No game build was produced. The updated sprite still needs an in-game visual comparison.

## 2026-12-13 — Title text slant

- Increased the Settings and Back to Title sprite shear to a top-to-bottom displacement of 26 percent of the glyph height, keeping the sprite centered. The angle is estimated from the title screenshot. Font identity across the name-entry and title artwork has not been established.
- Diff validation passed. No game build was generated.

## 2026-12-13 — Settings title sprite spacing

- Packed the original name-entry glyphs into a taller region of the existing title texture with proportional spacing and a two-texel outline. Kept the previous layout for other atlas sizes.
- Checked a selected-state preview against View Ranking using the original font data. Runtime sampling and alignment still need in-game verification. No build generated.

## 2026-12-13 — Settings title scale

- Increased the compact Settings quad from 89 by 17 to 97 by 19 logical pixels around the same center. Compared the preview with View Ranking and Exit. No build or in-game test.

## 2026-12-13 — In-game Settings follow-up

- Recorded the prototype, screenshot comparison and open design decisions for editable options in [In-game Settings](IN_GAME_SETTINGS.md). The latest screenshots show both selection states and remaining visual differences.
- Documentation only. Relative links and whitespace checked. No build or game test performed.

## 2026-12-13 — Planned in-game Settings options

- Updated [In-game Settings](IN_GAME_SETTINGS.md) with the approved options. Volume has separate Master, SFX and Music controls. Input configuration covers three players. Graphics API changes require restarting the game.
- Documentation only. Checked the option list and diff whitespace.

## 2026-12-13 — Laptop power and DPI notifications

- The 0.2.13 laptop sessions at 13:09:51 and 13:11:34 stopped on WM_POWERBROADCAST (PBT_APMPOWERSTATUSCHANGE). The 02:45:12 fullscreen session stopped on WM_DPICHANGED.
- crates/rbo-host-win32/src/callback_probe.rs now keeps those live notifications on the native path. The queued message keeps its ID and scalar WPARAM with a placeholder LPARAM for the guest. Dispatch uses the captured native MSG. The native window procedure delegates both messages to Windows without entering the x86 callback or applying a DPI-suggested resize.
- The 13:12:49 battery run recorded Stage 6 Area 4 at 42.07 FPS and 93.46 APS on average. The 1% lows were 9.69 FPS and 14.64 APS. A slow ten-second interval averaged 13.55 FPS and 52.50 APS, while D3D11 CPU encoding and submission took 61.03 ms in a nearby 10.06-second profile window. The sampled AOT hotspots include 00428D2C, 00427B60, 0043BE90 and matrix operations. These samples do not measure GPU time or establish the complete CPU time distribution.
- The battery run spent 18.38 of 23.38 seconds in pre-scene host services. The slowest individual service recorded was DirectSoundBuffer::Play at 812.80 ms. This is a separate startup finding.
- Checked diff whitespace. No build generated. Power transitions and fullscreen device geometry still need in-game verification.

## 2026-12-13 — Battery gameplay hot paths and audio service timing

- crates/rbo-recomp/src/aot.rs adds guarded forward links for the FOB dispatch blocks at 00428B17 through 00428B29. Small opcode-fetch and 0043BE90 list-scan successors can inline into their callers. The original Flow target, slice boundaries and node access order remain authoritative.
- crates/rbo-runtime/src/compatibility.rs inlines the live FOB context check and outlines the destroyed-context case. crates/rbo-runtime/src/x87.rs uses the matrix kernel's existing all-exceptions-masked requirement to avoid constructing a pending-exception error in its fast path. The integer conversion detects discarded significand bits with a trailing-zero count.
- crates/rbo-host-win32/src/callback_probe.rs aggregates outer-driver DirectSound calls by phase and service PC, including count, cumulative wall time and peak. These diagnostics measure completed synchronous services. Audio worker CPU time and service request decoding before suspension are outside this measurement.
- Checked diff whitespace and verified the equivalent x87 bit predicates with independent checks. No build or gameplay profile was generated. Measure the new audio totals and rerun the battery benchmark before changing the Fixed Timestep recovery policy.

## Session diagnostics ZIP archives

- The development and portable launchers save each completed logging session as a separate versioned ZIP, including sessions with a nonzero game exit code. The Results button points to the archive. Portable logs remain under UserData/Logs.
- The runners publish the completed archive before removing archived source files. A packaging failure preserves the session folder and exit status. Development configuration and its completion marker remain available for save recovery. Existing logs stay in their original format.
- The performance summarizer reads either native-errors.log or the session ZIP directly.
- Synthetic tests with Windows PowerShell verified archive integrity, preservation of development saves, collision fallback, script parsing and ZIP versus raw performance output. Game and portable builds were not generated.

## Signed launcher log archives

- The portable launcher generated by scripts/build_portable.py embeds the shared ZIP writer in the signed launcher payload. On runner exit it archives the new folder even when an installed older runner still writes directory logs. Legacy unversioned names recover the version from the session manifest. An unchanged Results pointer is left alone.
- The archive contains one session directory named after the ZIP. The performance summarizer reads both the new nested form and the previous flat form.
- Tested the actual generated launcher functions with Windows PowerShell using synthetic legacy and versioned sessions. Checked ZIP contents, the Results pointer, historical log preservation and summary reading. The GitHub channel and installed packages were not changed by this check.

## Consolidated local logs.zip

- The session archive writer now adds each finished session to one local logs.zip. Portable uses UserData/Logs/logs.zip and development uses out/manual-tests/logs.zip. Each session retains its own versioned directory and original diagnostic filenames inside the archive.
- Updating an archive uses a temporary copy and publishes the result only after the ZIP writer closes. A failed append retains the previous ZIP and the current session files. The signed launcher helper can still archive folders written by older runners.
- The performance summarizer accepts a session directory name and defaults to the most recently appended session. Verified two sequential sessions through the generated launcher in Windows PowerShell, ZIP integrity and explicit session selection. No network transfer is performed by the logging code.

## Portable ZIP location

- The portable runner and signed launcher now write UserData/logs.zip. Session folders inside the ZIP retain their version and timestamp. Results points to the new path. Logs written before this change stay in their previous location.
- Verified that the generated launcher appends two sessions to the ZIP in UserData in Windows PowerShell.

## Launcher updates at the same game version

- The GitHub client checks launcher sequence separately from the game version. A launcher-only acceptance runs the existing signed installation path and returns before the core delta download or reconstruction. A newer offered game version still uses its normal confirmation flow.
- Verified PowerShell parsing and simulated acceptance and rejection of a launcher at the same game version, no new launcher, and acceptance of a newer game version.
- Previously installed updater scripts gate both downloads on a newer game version. Those installations need a one-time updater script refresh through the existing migration path before they can see a same-version launcher update.
- Published launcher sequence 1797189143227 to all 17 existing Testing branches in the private update repository. Verified the signature with the existing update tool and confirmed the remote branch heads. Only the launcher script, launcher manifest and launcher signature changed. The core patch and core manifest were preserved.

## Gameplay catch-up under slow presentation

- Keep outstanding 120 Hz gameplay ticks across draws. Allow up to 24 consecutive updates before forcing a presentation. Menus retain their existing pacing.
- Treat gameplay clock gaps over one second and backwards clock jumps as discontinuities. Scene exits still account for unprocessed ticks. Sustained CPU overload can accumulate delay.
- Added regression cases for 5 and 10 FPS, a stalled presentation and persistent overload. Game performance remains unverified.

## 2026-12-13 — Reduce execution overhead in Stage 6 combat paths

- In rbo-recomp/src/aot.rs, link additional reviewed FOB instruction sequences directly, inline small dispatch and angle-normalization blocks, and specialize single-instruction fallthroughs. Keep instruction ticks, slice exits, checkpoints, indirect targets and the destroyed-context check.
- At 0043BEAE, reuse the head and next link on the verified back edge. Preserve guest tick accounting, read order on cold entry and resumed slices, and the original sequence of list writes.
- In rbo-runtime/src/memory.rs, use one checked page lookup for 16-bit and 32-bit reads on clean single-region pages. The general reader handles shared pages, quarantine, mapping errors and page crossings.
- At 0040F7B5, specialize the native vertex kernel with the ordered operand plan from the checked source bytes. In rbo-runtime/src/machine.rs, reuse decoded matrix words when both source pointers match. Preserve operation order, the x87 environment and the scalar fallbacks.
- Offline library tests passed for runtime (213), recompiler (9) and x87 numeric kernels (17). The reviewed dispatch test also passed and type-checked 12 generated routines against the read-only reference, with 52 reviewed direct edges. No game executable was built or run. The APS impact in Stage 6 Area 4 is still unmeasured.

## 2026-12-13 — Resizable window and aspect ratio preference

- The Win32 host enables resizing and maximizing in Windowed mode and presents using the current client dimensions. The guest retains the logical 640×480 client. Borderless and fullscreen keep their monitor geometry.
- The launcher and both runners save and apply Keep Aspect Ratio, enabled by default. Vulkan and Direct3D 11 fit the selected game aspect to the client or stretch gameplay when disabled. Legacy Direct3D 9 uses a fitted destination in its existing Windowed 4:3 mode.
- The window title shows the selected graphics API. The optional title FPS counter and its launcher preference were removed. In-game and diagnostic counters remain.
- Removed the native-wide Stage 1 Area 3 and Area 6 presentation enlargement. Source camera zooms and the Stage 2 Phreeoni presentation remain.
- Validated the launcher preferences and PowerShell syntax, checked the Win32 host, and exercised the aspect ratio calculations with unit tests. In-game visual acceptance remains pending. No game executable or package was produced.

## 2026-12-13 — Maintenance, local build rollback and functional checkpoints

- Audited the local workspace without following reparse points. Rotated five inactive binaries and their symbols through a verified ZIP archive. Preserved the active build and four alternatives, together with the existing evidence and user profiles.
- Added Build History / Rollback to the Builder. Activation checks build integrity and source compatibility, updates the selection atomically and retains the previous selection. Pending personal builds stay out of history until the artifact check passes.
- Added a single Player 1 defaults file for arrow keys and Z/X/C/V, a P1 reset button and clean Portable preferences. Existing settings survive updates and activation. No P2/P3 defaults changed.
- Replaced the active F0–F8 score with 14 weighted functional checkpoints in five categories. F0–F8 remain archived. The generator produces 20 SVGs and updates the README and STATUS.md. CI checks consistency.
- The synthetic retention and portable packaging tests passed. WinForms interaction, physical keyboard gameplay, live branch recovery on testers and public release packaging remain unverified.
