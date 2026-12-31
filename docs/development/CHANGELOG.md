# Development log

- S1A1 v0.2.987, 35 occupied enemy slots. Recompiler aot.rs and aot/block_dispatch.rs emit direct hot entry paths for 00447720 children 00446740, 00445ED0, 00446000 and 004460E0, scene 004483E0 and contact 004448D0. Interior resumes, linked calls, stack effects and stop checks remain. Runtime machine.rs and profiling.rs cache exact XY offsets at 0044690B with x87 control and incoming/outgoing status (offset_quad), share equivalent XYZ projections at 0040F7B5 and precompute FOB CMP flags for 00428ADA and 00427B60. Addresses indicate reviewed execution sites, functional labels inferred. Host gameplay_metrics.rs reports RBO_OTHER_LOAD by occupied count and update delta. Ratios normalize frame residuals and do not attribute time to individual enemies. Runtime presentation.rs coalesces unchanged 00410D80 visual metadata, including during recovery. Guest queue writes and ticks remain live. Vulkan frontend.rs, renderer.rs, d3d11/mod.rs and render_lane.rs reuse identical geometry across command positions, clip raw projected vertices early and start bounded batches earlier on the optional worker. Runtime files/prefetch.rs increases speculative image and archive prefix reads. No clock, arithmetic precision, worker default or installation changes.
- Validation only. Parsed 11 Rust sources and a synthetic dispatch fragment without compiling. Checked 128 cached flag cases and a 100000-operation queue collision model. Added Rust tests for direct calls, cached offsets, opcode boundaries and tag collisions. Tests unexecuted. No builds, launches, tools installed or publication. Pending performance and equivalence checks against 8b27c3ff and b5b07a47, especially 30 s idle and 30 s at 35 occupied slots, non-replayed FPS, low 1%, APS, HUD and texture order. Worker timing applies only with RBO_RENDER_THREAD=1. Read-ahead cannot guarantee elimination of synchronous loads.

- S1A1 v0.2.987 macro round. Runtime files.rs and files/prefetch.rs reduce path allocations, avoid redundant normal Windows archive probes, split slow open timing, warm the BG01 prefix on a bounded worker, and skip large speculative PAC tails. Host lib.rs, callback_probe.rs, ddraw_session.rs and vulkan_session.rs trigger warming, prepare pending texture conversions and retain bounded upload scratch. Runtime machine.rs and profiling.rs plus recompiler aot.rs fuse checked 00447720 setup, retain more exact matrix results, reuse complete XYZ projections, group inactive layers and pair actor/scene reads. Host gameplay_metrics.rs reports residual cohorts and sampled register matches. Vulkan renderer.rs and render_lane.rs skip clean spans, group uploads and bypass synchronous hot locks. scripts/profile_entities.ps1, scripts/compare_opening.py and docs/vulkan-render-thread.md cover isolation and historical comparison. No new tools, builds, launches or publishing. Parsed 12 Rust files and PowerShell. Matched 90 source bytes, ran 10,000 offset, 20,000 layer and 3,000 range model checks and replayed the comparator on 55 openings. Rust tests added but unexecuted. Pending compilation, live equivalence, texture inspection, APS and performance validation. BG01 prefix is speculative and register matches are not proof of ownership.

- S1A1 recovery. Updated rbo-recomp aot.rs and aot/block_dispatch.rs to restore forward links and small-block inlining for 00447720 by default. Kept structured draw as an experiment. Vulkan render_lane.rs and renderer.rs now opt into worker and indexed quads separately and skip worker barriers without a worker. Added isolated variants to scripts/profile_entities.ps1 and a read-only opening comparison in scripts/compare_opening.py. Documented in docs/vulkan-render-thread.md. Rust and PowerShell syntax checks passed. Compared sessions 0813ca37 and 14167e33 (215.760 to 167.791 FPS, low 105.794 to 98.588). Checked the stability exception and dispatch reporting with 67f3a677 versus 14167e33. No builds or gameplay tests. Recheck generated links, rendering, x87 equivalence and three gameplay phases on the next user build.

- Added sampled update timing and host render timing grouped by updates and repeated frames. Log FLDCW changes and DirectDraw cooperative flags. Optional RBO_FPU_F64=1 compares scalar arithmetic results bit for bit inside linked 00447720 dispatches while preserving the x87 result. Batched kernels and unlinked continuations are outside this comparison. Runtime validation pending.

- Fixed round 9 record-scan entry at 004448D0. Emit the call target and return address from the decoded CALL, which targets 0043BE60. The previous hardcoded target 00443960 caused a null-derived read at 00443996. Runtime validation pending.

- Round 9. Expanded the checked x87 vertex batches from four to eight on longer runs, keeping four as the limit on shorter runs and respecting action and instruction budgets. Added checked stack setup for the FOB entry at 428AA0 and record scan at 4448D0. Linked the script stack operation at 427020 and added RBO_UPDATE_PEAK to attribute slow frames with at least three logic updates. Runtime equivalence and performance pending.

- Round 8. Updated aot.rs and aot/block_dispatch.rs, runtime machine.rs, memory.rs, profiling.rs and host gameplay_metrics.rs. Narrowed 4483E0 forward linking, grouped checked record/actor loads and scene stack setup, linked the FOB jump-table block and selected logic helpers, expanded local flow for 43FD50, 43FB10, 43F830, 442230 and 43E730. Preserve original FILD/FSTP and fallback ticks. Halved draw-child sampling with corrected weight. RBO_OTHER_PHASE estimates residual by window from detailed samples. RBO_LOGIC_PHASE measures sampled dispatches inside updates, including nested work. RBO_ENEMY_WINDOW counts occupied slots and scene visits separately. Five original entry hitches had ReadFile at 20000410 and 37–43 ms file time. RBO_HITCH now includes requested bytes. Checked source signatures and 100,000 offset cases. Added alias/partial-budget test. Pending compilation, differential execution and equivalent 30-enemy runs. AI versus collision ownership remains unconfirmed.

- F10 crash 0044B00B. AOT reset stores in 0044AEC0 now extend four runtime free lists by 32 nodes each in development. Poison Spore capacity checks include all four lists. Unlimited waits at capacity. Static verification only, gameplay pending.

- Fixed the development F10 Poison Spore path after two null accesses at 0045E971. The original reset builds a 35-node auxiliary pool with stride 468. Development redirects the reset bounds to a separate 67-node pool, retaining three nodes above the 64 enemy slots. Spawn capacity is bounded by vacant slots and both free lists, checked again before each spawn. Log individual successes and stop a refill when capacity is exhausted. Runtime validation pending.

- Round 7. Developer F10 loads Poison Spore, offers Spawn maximum and refill, and uses 64 total slots (32 outside development). Existing enemies and object/resource limits still apply. Keep RBO_PORING log keys. Share stack checks at 447720, 4483E0, 445ED0 and 43B0A0, link 4483E0 blocks, batch register restores including 446000/4460E0, skip irrelevant widescreen comparisons, and reuse clean reads in the FOB and entity paths. RBO_ENTITY_WINDOW and RBO_ENTITY_FUNCTION report sampled work and dispatch costs per gameplay window. Visits are not unique enemies. No changes to x87, tick rate or replay policy. Pending build and runtime validation, including AI/collision attribution.

- Fixed intermittent F10 access across developer launches. Logs 142300 and 142420 alternated between 50 and 32 slots because secondary sessions were excluded. Enable diagnostics for every local development runner session. Reap exited process wrappers before Play decides whether the new session needs isolated saves. Portable runner continues to clear the debug flag. PowerShell syntax checked without building.

- Fixed disabled F10 in session 140307 (RBO_PORING_CONFIG enabled=false slots=32). The development runner now identifies its local source checkout and enables the debug flag for the primary session even when an already-open launcher has the old Play handler. Portable packages use portable_runner.ps1, which clears the flag. PowerShell syntax checked. No build or game run.

- Fixed repeated 0112/F100 crash following session 134949. Bare SC_KEYMENU is swallowed in the live window independently of developer access, including queued delivery. F10 access now uses the machine's existing developer-only 50-slot configuration. RBO_PORING_CONFIG records the effective settings at startup. Syntax checked without building.

- Fixed F10 session 134747 failing on WM_SYSCOMMAND / SC_KEYMENU (0112 / F100). Consume the bare native keyboard-menu command in developer sessions and keep it out of guest marshalling in the queued path. Syntax checked without building.

- Fixed E0308 in the 50-slot AOT generator check by converting its diagnostic String to the generator's boxed error. No build performed.

## 50 simultaneous enemy slots in developer sessions

- The AOT generator redirects the verified slot reset, scans, allocation and release to a separate 50-slot guest region when launched with the development debug option. The normal guest table stays at 32. References used by adjacent structures at 004222A1 and 00422D49 are preserved.
- The F10 menu and refill use the same table and capacity as the game. The shared object allocator and occupied stage slots can reduce the number of extra Porings available.
- Syntax and whitespace checked. Test fixture covers the final extended slot. No build or gameplay test performed.

## Developer launcher Poring refill

- F10 is enabled by the local development launcher's primary Play session. The portable runner clears the opt-in. The setting is a launch flag for diagnostics, not an authentication mechanism.
- Unlimited mode refills free slots at most once every 120 logic updates while the same local stage and area remain active. The existing 32-slot simultaneous limit still applies. F10 can stop the refill. RBO_PORING logs each batch.
- Checked syntax and whitespace without making a build or launching the game.

## F10 menu crash on Cancel and quantity selection

- Both 133454 and 133548 sessions stopped on native message 0093 before spawning. callback_probe.rs keeps Windows UAH menu notifications 0090–0095 in DefWindowProcA and keeps both native parameters out of the guest queue. Added routing assertions.
- poring_debug.rs retains its menu guard through DestroyMenu and handles owner-draw notifications. RBO_PORING_MENU records the selection (zero for dismissal), RBO_PORING_BEGIN distinguishes the start of spawning from RBO_PORING completion.
- Static syntax and whitespace checks only. No build, game run, tool installation or settings changes. Retest cancellation and one Poring in a local stage.

## Offline F10 Poring load test (Windows)

- callback_probe.rs intercepts F10 on the outer live game message pump and opens poring_debug.rs after DispatchMessage service completion. The native menu offers 1 through the current number of free enemy slots, with Esc to cancel. Menu time is excluded via the existing source clock and metrics pause boundaries. Start a new 10-second sample after each selection.
- Read-only analysis of base code and SystemDataTable.FOB. Resolve the exact enemy path in the 004310A0 filename array, reuse the 00421E40 bank or request it through 0043D6C0 as at 0042B59E. Check 00421E80 slots and 0043C970 allocator, then invoke 00421F80 via a saved cdecl guest frame using the 00422816 stack layout. Slot count and lookup are confirmed statically. Spawn coordinates, event defaults and behavior across stages remain experimental. RBO_PORING logs requests, successful allocations and remaining capacity.
- Diagnostic use only. Extra enemies affect gameplay, can occupy upcoming wave slots and are outside recorded player inputs. Avoid saving benchmark replays. Uses the gameplay metrics gate (excludes recognized ranking replays, cannot distinguish every demonstration). No changes to original resources, timing rate or x87 implementation.
- Added synthetic tests for name and slot filtering and cdecl register restoration. Rust syntax, formatting of the new module and whitespace checked. No build, test execution, game launch, tool installation or configuration changes. Verify F10 in a local stage, cancel, then try one and five before larger groups.

## Round 6 - per-object drawing and controlled profiling

- 00446740 groups FILD and two independent field loads on a checked page. The signed input goes through the same x87 method. 00445ED0 now uses the graphics load groups. Both and 00446000/004460E0 allow bounded forward links. The latter pair lowers zero-and-load byte sequences with the original flags and fault order.
- RBO_DRAW_CHILD samples 1/4 of detailed gameplay calls independently. sampled_calls and sampled_linked_ns are raw samples. estimated_ms_per_detailed_frame multiplies by four. Linked spans may overlap. No simulation or replay policy changes.
- PAC reads of at least 64 KiB can start bounded read-ahead after a seek. Small random probes still bypass it.
- Optional optimized BuildOnly experiments in scripts/build_initialization.ps1 accept -GuestThinLto -GuestCodegenUnits 8 (compare 1, 8 and default separately). Use -GuestPgo train -GuestTrainingSession round6, exercise S1A1 idle and combat plus S6A4, exit normally, then scripts/profile_guest.ps1 -MergePgo -GuestTrainingSession round6 and -GuestPgo use with the same session in the build script. Use a fresh name for each training set.
- scripts/profile_guest.ps1 -GameProcessId PID -Seconds 10 records a Samply profile with executable hash and earliest surviving thread ID as a main-thread candidate. Verify against the game loop stack. Compare uninstrumented runs separately. No training or compilation performed here.

## Round 5 - CPU and submission profiling

- crates/rbo-recomp/src/aot.rs groups up to twelve full-width integer register operations with local values, backward flag liveness and a scalar budget fallback. Extend bounded forward links to 00448A90, 0040FAD0 and 00464C70. Runtime memory.rs reads adjacent clean-page words from a single checked slice.
- aot/block_dispatch.rs, runtime machine.rs and profiling.rs and host gameplay_metrics.rs report RBO_DRAW_CHILD for detailed gameplay samples inside 00447720. Linked spans can include nested work and end at a service boundary. Renderer queue reports include submission waits in nanoseconds.
- scripts/build_initialization.ps1 accepts GuestSymbols and GuestDisableDebugAssertions as independent optimized BuildOnly experiments alongside GuestThinLto and GuestPgo. scripts/profile_guest.ps1 supports a 10 s Samply attachment by GameProcessId, MergePgo with matching llvm-profdata and opening an existing RenderDoc Capture.
- Rust AST and PowerShell syntax checks passed. Independent model checked 50000 flag-mask sequences. Generated execution, external profiling, PGO, Thin LTO, APS and FPS measurements await separate runtime tests. No tool installation or game build.

## English WIP replay labels

- Translate replay saving prompts, slot selection and replay metadata labels in the English runtime copy of RESULT.IMG. Use DF_SOUW5_12 at 14 px for red gradient headings and prompts and 12 px for metadata. Leave the numeral rows and PAGE sprites intact. Checked source glyph widths and whitespace without compiling. Verify draw placement and tint in gameplay.

## Tavern keeper after defeat

- Translate the post-defeat tavern reply using the existing English WIP dialogue profile. Scope is limited to the two lines in the runtime lobby atlas.

## Round 4 — direct graphics flow and vertex preparation

- The AOT generator links decoded forward edges throughout 00447720 within a 2 KiB function bound. Back edges use the local loop. Block budgets, stop boundaries and x87 operations still use the existing paths.
- The renderer reuses the comparison already performed for geometry-only submissions. The packed mirror refreshes upload spans and skips the verified clean gap.
- Whitespace check passed. The installed toolchains lack rustfmt. Runtime performance and generated code execution require a gameplay test. Early resource preloading remains open.

## Round 4 — linked dispatch and opening diagnostics

- Linked calls through 00447720, 00446740 and 004483E0 now check the slice once while preserving guest stack writes and the original boundary fallback.
- RBO_OTHER_FUNCTION ranks the residual samples independently of the general CPU top 30. Close profiling separates handle lookup, resource drop and bookkeeping. The resource worker starts during file-service initialization.
- Static whitespace check only. Generated code, gameplay and non-replay FPS remain to be tested. Resource preloading and removal of redundant graphics work remain open.

## Font Lab user-supplied atlases

Font Lab extracts 62 Latin glyphs from the supplied alphabet and lists eight title sheet regions as sprite references. Source atlases stay in ignored out/font-lab-atlases. Glyph count and generated preview checked with --prepare. Exact font names and browser rendering remain unverified. No game build or tool installation.

## Round 3 — opening CPU cost

Stage 1 Area 1 Vulkan 191243 / 004711 / 005259. Non-replay FPS 145.088 / 140.597 / 138.379. One-update median interval 6.886 / 7.133 / 7.244 ms. Guest cost 5.876 / 6.059 / 6.179 ms. These observations identify CPU pressure but cannot isolate a single cause.

- crates/rbo-recomp/src/aot.rs only groups adjacent loads with matching addressing terms. Mixed stack and object triples in 00447720 can fall through to scalar reads and block a subsequent pair. Keep page checks and instruction fallback.
- crates/rbo-runtime/src/machine.rs compares vertex coordinates before matrix data and moves sampled dispatch into a separate routine. Same sample decisions, tick schedule and x87 arithmetic.
- Checks: Rust parser, diff whitespace and independent sample routing model. No build, game execution, tools installed or configuration changes. Verify generated code and measured non-replay lows on the next run.


## Round 2 — Stage 1 Area 1 performance regression

- rbo-recomp/src/aot.rs and rbo-runtime/src/machine.rs restore the separate checked 00447720 entry and lookup, and the previous direct-branch window sizes. Keep FOB and other local dispatch improvements.
- rbo-render-vulkan/src/frontend.rs checks only the matching geometry slot before preparing vertices. Vulkan replay estimates in rbo-host-win32/src/vulkan_session.rs use the end of the actual presentation, excluding downstream diagnostics.
- rbo-host-win32/src/gameplay_metrics.rs retains large-hitch attribution and aggregates while limiting overlapping verbose events on severe stalls. Keep file close and PAC behavior, 120 APS and x87 operations.
- Checks: rustfmt syntax, git diff whitespace, review of emitted entry guard. No build or gameplay validation. Compare fresh-frame FPS, 1% low and replay counts independently. A single run cannot isolate the original regression.


## Tester gameplay CPU, recovery and queue review (after 0.2.987)

- Points 1, 3, 5–7, 11, 13–19 and 21. rbo-recomp/src/aot.rs and aot/block_dispatch.rs, rbo-runtime/src/machine.rs and memory.rs. Fuse the verified 00447720 stack entry with record selection and defer SUB flags until a fallback needs them. 0043AF10 and matching blocks load three independent components from one validated page. Extend direct forward edges and local dispatch, keeping scalar slice exits. Addresses describe observed code patterns. Partial coverage of complex functions, register allocation still belongs to LLVM.
- Points 2 and 10. rbo-runtime/src/fixed_step.rs and rbo-host-win32/src/callback_probe.rs. Offline recovery can draw after 12 updates and 100 ms of ongoing recovery. Keep debt, 120 Hz and the 24-step ceiling. Coalesce voluntary yields during recovery.
- Points 4 and 12. rbo-host-win32/src/gameplay_metrics.rs. Six extra owner counters, all-area hitch reporting. Below 33 ms only every 16th frame is eligible for detailed slow logs. Aggregates still include all frames. Compare log counts using a common threshold.
- Points 8, 9, 20 and 24. machine.rs uses the current globals page for eligible FOB operands and blends more input bits into vertex and dot cache indices. Full operands and x87 state still determine hits.
- Points 23, 25–27 and 30. rbo-render-vulkan/src/frontend.rs and renderer.rs. Probe adjacent geometry slots before preparing vertices. Reuse alternate pipeline and uniform entries and consecutive texture bindings. Split large dirty uploads around one clean gap of at least 64 KiB. Preserve draw order. Guest drawing still executes before host plan validation.
- Points 28–29. rbo-runtime/src/files/prefetch.rs releases speculative capacity at EOF and on queue rejection for subsequent PAC and image reads. No predictive scene preloading or change to native close semantics.
- Point 22 pending. No target/guest-pgo/gameplay.profdata available. PGO and ThinLTO comparisons require builds. No tool installation or configuration changes.
- Checks: Rust syntax via rustfmt, whitespace check, independent Python models of 5,000 upload patterns and 100,000 timing polls. Added Rust regression cases for credit retention and load rejection. No builds or test binaries run. Type checking, generated execution, visual equivalence, frame times, profiler overhead and the impact on slow systems await validation.


## Stage 1 Area 1 opening and update timings (185025)

See [measurements and 48-point review](opening-185025.md). Changed rbo-recomp/src/{aot.rs,aot/block_dispatch.rs}, rbo-runtime/src/{machine,memory,x87,profiling,graphics,files,files/prefetch}.rs, rbo-render-vulkan/src/{frontend,renderer,d3d11/mod}.rs, rbo-host-win32/src/{gameplay_metrics,vulkan_session}.rs and scripts/build_initialization.ps1. Guarded CPU paths, graphics reuse, PAC reads, metrics and opt-in compiler experiments. Static checks only (Rust parsing, PowerShell parsing, diff whitespace, independent arithmetic/slot models and dispatch graph). No build, Rust tests or gameplay verification. Timings precede edits.

## Gameplay opening window – CPU dispatch and Vulkan queue reuse

Scope is shared gameplay code. Stage 1 Area 1 is the benchmark. Target 300 FPS over the first ten seconds (3.33 ms/frame). Previous local capture about 152 FPS, 79 low, 119.9 APS. The older ~198 FPS run had more replays, which is a correlation, not proof of a CPU regression. The slower capture predates the six-way split.

1. rbo-recomp/src/aot.rs and aot/block_dispatch.rs give 00447720 a direct first entry and bounded 1 KiB forward chains.
2. 00446740 uses the same dispatch path and pairs independent MOVs. Its x87 instructions keep their source order.
3. rbo-host-win32/src/gameplay_metrics.rs ranks residual samples separately in RBO_OTHER_SUMMARY, including the unlisted tail.
4. RBO_PRESENT reports non_replay_fps and non_replay_low_1pct alongside existing RBO_METRIC and RBO_CADENCE. Compare reason=opening_10s. These counts exclude explicit blits, not identical draws.
5. rbo-render-vulkan/src/renderer.rs validates the previous plan before packing, tracks dirty vertex commands and patches the resident mirror with one aligned upload. Copy barriers and resource identity remain mandatory.
6. rbo-runtime/src/fixed_step.rs and rbo-host-win32/src/{session_metrics,vulkan_session}.rs allow residual offline time after render-only draws and estimate the next blit from the previous replay. No guest update or draw is discarded. Same tick credit, 120 Hz rate, debt rules, deadline reserve and replay cap.
7. Direct first entry and expanded links for 004483E0 and 00401850. Recursive traversal stays external.
8. Same for 0043AF10 and 0043B0A0 with existing transform shortcuts intact.
9. Local dispatch for 0040FAD0, 00440550, 00464C70 and graphics helpers. Back edges stay iterative.
10. Extra FOB handler links and shared clean-page read of live slots. No stale opcode cache.
11. rbo-runtime/src/{memory,machine}.rs validate pairs together and use a straight-line instruction budget guard. Partial budgets or failed validation take scalar paths.
12. rbo-runtime/src/profiling.rs mixes high PC bits into the exact-key owner cache. RBO_PROFILE_FUNCTIONS=0 disables function sampling for comparison.
13. rbo-runtime/src/files/prefetch.rs skips speculative EOF work after known size and answers logical cursor queries without waiting. No additional deferred close. Native close latency remains possible.
14. Vulkan skips redundant default viewport/scissor commands and avoids querying uniform alignment on reused plans.
15. Existing local partition declarations place 00447720 and 00446740 in separate libraries. Extended inline eligibility for small graphics blocks across library boundaries. No change to partition membership policy.

Static checks only. Parsed eleven Rust files with tree-sitter, checked call lists for cycles and modelled 5000 dirty streams against full packing. Added Rust tests for pairs, replay accounting and EOF. No compilation, execution of Rust tests or game benchmark. Validate FPS, APS, visual output and hitch timings after a user build.

## Parallel launcher compilation and dependency-only release preparation

- build_cache.ps1 and portable_recompile.ps1 share the six size-balanced Cargo partitions with development. The bundled precompiled engine path uses native rustc workers with private incremental directories in BuildCache/cargo-target/native-parts-v1. Worker count is limited by logical processors and free memory, with a two-worker fallback. SHA-256 receipts cover source membership, module content, engine/runtime and tool inputs. RBO_LIBRARY logs worker count, cache status and compile_ms. The dispatcher links all six externs and the runner receives their dependency directory. The fallback Cargo path caches offline resolution and requests timings. The installation transaction, independent backup recovery, x87, native optimization level and 120 APS clock remain unchanged.
- rbo_builder.ps1 and builder_job.ps1 run dependency-only publishing after local packaging and size verification. The upload phase supports progress, ETA and Stop. The EXE remains local on failure or cancellation. Retry with Publish Dependencies. Publish Release and repo updates remain separate. build_standalone_installer.py no longer seeds the local launcher Downloads cache. The publisher uses out/release-components.
- test_build_cache.ps1 passed under PowerShell 5.1 and 7 with mock workers, cache hits, single partition invalidation and tool changes. Six offline test_release_components.py tests passed. Temporary mock jobs verified successful, failed and cancelled dependency-only paths without network. Real source fixture produced identical six disk and memory keys across 2,831 groups. The repopulated six downloads were moved to a separate local backup for the cold test. No tools installed, native compilation, publication or game execution. Real GNU linkage, download timings and gameplay still require testing with a newly packaged installer.

## Development compilation and deferred rollback history

- set_current_build.ps1 serializes selection with retain_builds.ps1 and queues one hidden worker after activation. RBO_HISTORY points to out/launcher/history-*.log. A busy or failed worker can defer cleanup. Check history_ms separately from Builder latency. prepare_build_retention.py uses duplicate-plan.json only for personal EXEs with identical retained peers and no symbols. The worker pins and checks those copies before retirement. Normal archives and ten-build rollback remain.
- build_cache.ps1 and build_initialization.ps1 split the development guest into six size-balanced Cargo libraries, leaving group bodies, clock, x87 and the standalone installer path alone. First use refreshes generated sources. Cargo manages compatible intermediates under target/native-objects per profile. A truly cold comparison must also isolate this directory, in addition to target/debug, rbo-generated and the shared target. --timings records crate costs in cargo-timing.html when available. No initial prebuilt cache is distributed.
- test_build_retention.py passed 11 cases. Separate synthetic Windows worker check retained ten of eleven fixtures without a duplicate ZIP. test_build_cache.ps1 passed in PowerShell 5.1 and 7 (partition checks on 7). Temporary mapping check reconstructed the original dispatcher across 2,831 modules. No compilation, publication, gameplay measurement, installations or system configuration changes. Cold <120 s and warm <10 s are unverified goals.

## Repeat development builds and history checks

- prepare_build_retention.py skips generated subtrees, verifies candidates in parallel and stores short-lived personal archives without compression if a 1 GiB reserve remains. Ten builds, selection pinning, archive verification and rollback checks remain. set_current_build.ps1 logs history_ms.
- build_cache.ps1 and build_initialization.ps1 reuse verified module bytes and hashes under the cache lease, copy independent snapshots in up to four batches and log snapshot_ms within prepare_ms. Offline dependency preparation uses manifests, locks and Cargo configuration. Cargo still builds locked and offline.
- Extended test_build_cache.ps1. Synthetic tests passed on PowerShell 5.1 and 7 (parallel snapshots and dependency tests on 7). All ten test_build_retention.py cases passed. A temporary snapshot verified 2,833 hashes, 2,832 reused. Guest hashing and snapshot took 1.50 s excluding independent audit. The 5-10 s total target remains unverified. No build, game execution, publishing, tool installation or configuration changes.

## Incremental native title-frame compilation

- Builder and launcher isolate translated modules in a generated Rust library. The first use refreshes the old cache. Later runs verify the generated sources and image, preserve unchanged library timestamps across runner changes and recover the prior project after interrupted replacement.
- Development uses Cargo dependency tracking and independent build snapshots. RBO_BUILD_TIMING records preparation and compilation in milliseconds. The packaged engine caches the library and executable separately with SHA-256 checks and independent incremental object directories. A new installer is required to ship these scripts.
- scripts/test_build_cache.ps1 passed with synthetic inputs on PowerShell 5.1 and 7 (reuse, runner-only change, corruption, missing file and generation failure). No native build, publication, timing benchmark or gameplay test. No changes to x87 or the 120 APS clock.

## Shared dependency uploads and Builder cancellation

- build_standalone_installer.py versions the routing format. publish_release.py checks remote SHA-256 and size, resumes confirmed draft assets and uploads missing bytes. New prereleases reference earlier public kit tags in their description. Keep those tags and descriptions available while referenced. Older installers still need all their assets under their own tag.
- portable_recompile.ps1 reads the public route list once when a download is needed, restricts tags to kit identifiers and retains local hash checks. The public GitHub API must be reachable.
- rbo_builder.ps1 and builder_job.ps1 show byte progress and ETA in Publish Dependencies. Detener requests cancellation between upload chunks before finalization. Confirmed assets remain in the draft. Restart Builder for these controls.
- Six offline tests in test_release_components.py passed, including mocked reuse, draft resumption and stopping. Checked PowerShell parsing, Builder validation, simulated download routing and the existing installer manifest. No new build or live publish by this change. UI and live transfer still require validation.

## Restore Windows GNU import libraries for standalone builds

- build_standalone_installer.py collects required WinAPI archives and versioned windows-targets imports from Cargo build-script events. portable_recompile.ps1 adds a native search path and invalidates the previous link receipt.
- test_release_components.py covers missing imports and selective inclusion. Four tests passed. Reconstructed Cargo events from existing build script outputs matched all 15 unique missing imports in job d4cb12cde4544444a58577e453edece5. PowerShell parsed. No build or publication. The revised installer and dependency channel still require a real linkage test.

## Builder dependency-only publishing

- rbo_builder.ps1, builder_job.ps1 and publish_release.py add Publish Dependencies for an existing installer. It checks the manifest channel and components, then uses the dependency prerelease only. Update Github Repo remains source-only.
- Parsed both scripts and checked v0.2.985 locally. Mock routing selected six components without invoking stable publication. No UI run, build or upload.

## Single launcher distribution

- build_standalone_installer.py keeps internal packages in out/release-components and primes the developer's verified BuildCache. installer_bootstrap.ps1 uses that cache during validation. portable_recompile.ps1 fetches missing parts on Build. publish_release.py stages them in a separate public prerelease before uploading the single stable EXE. Older split installers require repackaging before publication.
- Moved six existing 0.2.98 archives out of Release after SHA-256 verification and populated the local cache. Offline lookup checked with download and extraction stubbed. Mock publishing, three component tests and PowerShell parsing passed. No build or publication. Clean-machine download and real launch remain untested.

## Release engine artifact discovery (0.2.98)

- build_standalone_installer.py accepts hashed Cargo artifacts under both debug/deps and debug/build/<crate>/<hash>/out. Only files reported by Cargo are packaged. Missing dependency diagnostics now include names.
- test_release_components.py covers both layouts and a missing dependency. All three tests passed. Replayed the selector with synthetic Cargo messages using existing local artifact paths (116 files, three required direct dependencies). No build, publish or end-to-end validation.

## Precompile shared code and reuse local game objects

- build_standalone_installer.py prepares the generator, WinForms helper assembly and optimized dependency libraries at release packaging. The standalone download uses six SHA-256-addressed ZIPs (metadata, generator, engine, libraries, Rust tools, media). No game code or data is included. aot.rs resolves the packaged generator's metadata beside it.
- publish_release.py validates the components and optional binary deltas before upload. Deltas reuse byte-identical compressed ZIP records from a local predecessor. portable_recompile.ps1 verifies the base, delta and reconstruction, falling back to the full component. installer_bootstrap.ps1 handles local validation. recompile_dialog.ps1 displays per-download ETA.
- build_cache.ps1 hashes paths in deterministic order. build_initialization.ps1 enables incremental shared dev compilation, skips formatting cached generated sources and avoids debug symbols for that path. The standalone path still generates Rust locally, invokes rustc directly with prebuilt dependencies and incremental objects, and verifies an executable cache hit. No independent machine-code backend or incremental PE linker. APS scheduling and x87 semantics unchanged.
- test_release_components.py uses synthetic data only. Verified delta reconstruction, wrong hash rejection, stable archive naming and six-component manifest checking. Parsed scripts. No tool installation, game build, publication or runtime tests. Next validation needs a real clean and warm build, launcher timing, game verification and gameplay profiling. Incremental caches consume additional disk space.

## Download compiler dependencies on Build

- Standalone release packaging creates a launcher below 100 MB and a separate versioned compiler ZIP. Publish Release validates the pair and uploads both before making its draft public.
- Build downloads the kit to the local BuildCache and verifies the byte count and SHA-256 from the launcher manifest. The build dialog displays download progress and ETA. Cached kits are verified before reuse. Legacy bundled installers keep their previous path.
- Verified script syntax and package metadata handling without generating a build or publishing.

## Stage Select English spacing and shadow

- Keep MS_G12 at 13 texels and 95 percent width. Use half-texel tracking, a 1.5-texel antialiased outline, 115 percent intensity and 100 percent soft-shadow opacity for all eight English descriptions. Keep wrapping and reserve space for the shadow inside the map.
- Rust syntax, whitespace and layout arithmetic checks only. No build.

## Stage Select English typography adjustment

- Apply MS_G12 at 13 texels, 95 percent width, 120 percent intensity and one-texel outline to all eight English descriptions. Keep zero added tracking, the existing soft shadow and the map wrap. No changes to the heading, Japanese or player bubbles.
- Rust syntax and whitespace checks only. No build.

## English Stage Select and player bubble typography

- Stage Select descriptions use MS_G12 at 14 texels, 90 percent width, 135 percent intensity, two-texel outline and the existing soft shadow. Wrap within the map and reduce line pitch when necessary. Heading and Japanese paths remain intact.
- Player dialogue and skill bubbles use minus two texels of tracking and 125 percent intensity, keeping their original box geometry.
- Static syntax and whitespace checks only. No build.

## Stage Select English text height

- Adjust all eight English (WIP) descriptions in vulkan_session.rs to a 14-texel cell height and line pitch, retaining the 12-texel horizontal scale and map wrap. Preserve the header sprite and original Japanese path.
- Rust syntax and whitespace checks only. Confirm visible height against the header in game after the next build.

## Repeat the completed offline frame and avoid speculative close waits

- Vulkan/OpenGL recomposes the completed target after a successful offline present. The previous guard rejected queues with copies, additional targets or missing explicit clears. Repeat presentation uses the same 120 Hz deadline and only Immediate or Mailbox.
- Loose IMG read-ahead is speculative only for fully shared handles without delete-on-close. Close drops an outstanding read-ahead receiver for those handles. Other IMG handles read on demand and close synchronously. RBO_FILE_CLOSE adds the resource kind to slow closes.
- Static checks only. Compare Stage 1 Area 1 opening with EX3 (490 mean, 428 low) and verify replayed and close timings in the next run.

## Offline gameplay replay before the next guest draw

- fixed_step.rs, vulkan_session.rs, modern.rs and renderer.rs: after a successful offline gameplay presentation following a tick, re-encode the retained single-target queue up to three times within the remaining credit. Require explicit color and relevant depth/stencil clears. Reserve 450 microseconds for polling. RBO_QUEUE replayed counts successful additional presentations of the same state. Wgpu only.
- aot.rs and machine.rs: specialize stack setup for 00447720, 00446740 and 00401850 with byte, block, budget and stack checks. Keep scalar fallback, original arithmetic and x87 ordering. Prefer inlining small blocks in those routines.
- Static syntax, prefix and stack layout checks only. Validate replay eligibility, actual APS, frame lows and HUD with next Vulkan session. No build.

## Gameplay queue preparation and hitch diagnostics

- frontend.rs reuses vertex validation for exact cached inputs in Vulkan, OpenGL and D3D11. renderer.rs updates only the differing aligned range of an existing GPU buffer. Full allocation and upload remain on growth. RBO_QUEUE separates comparison, rebuild and reuse times when profiled.
- aot.rs and block_dispatch.rs add direct calls and local branches for graphics helpers and logic routines. Verified direct call targets and the acyclic graph against previous generated code. Scheduler and x87 instructions remain unchanged.
- files.rs logs slow CloseHandle time split between the resource drop and bookkeeping.
- Syntax and whitespace checks and modeled upload range checks only. No build. Guest draw generation still executes and whole-queue replay before that point remains pending, as do object-level attribution and gameplay validation against EX3.

## Gameplay queue preparation and update dispatch

- rbo-render-vulkan/src/{frontend.rs,renderer.rs,d3d11/mod.rs}: cache 4096 exact screen geometry entries. Vulkan/OpenGL retain one ordered gameplay plan up to 16384 slots. Reuse bindings and buffers, refresh changed vertices, invalidate on copies, resource generations (Arc identity), area or state changes. Live pass encoding and guest side effects remain. RBO_QUEUE counts submissions, not pixel differences.
- rbo-runtime/src/{services.rs,machine.rs}, rbo-recomp/src/{aot.rs,aot/block_dispatch.rs}: validate indexed packets together with scalar fallback, avoid uppercase allocations, guard 004483E0 prologue by bytes and stack, link 159 direct edges including logic and scene helpers. Clock, recursive dispatch and x87 unchanged.
- rbo-host-win32/src/gameplay_metrics.rs: RBO_CADENCE separates presentations with and without updates and mean times per update count. Compare opening_10s in 1/1 and 6/1, then combat lows in 6/4 with Magnum Break or Thunder Storm.
- Checks: Rust syntax, whitespace, acyclic targets against existing generated sources, original bytes and 10000 modeled stack layouts. Added tests for queue invalidation, stack fallback and timing bins. No build or test run. Verify graphics, memory, APS and tail latency on next dev update. EX3 untouched.

## Gameplay CPU dispatch and Vulkan capture

- rbo-recomp aot.rs and aot/block_dispatch.rs, rbo-runtime machine.rs: guard the 0043B0A6 stack sequence by original instruction bytes and available steps, link transform helpers, 00401850 and 004448D0 calls, widen forward links and register move groups for scene traversal. Recursive calls still exit. No scheduler or x87 changes.
- rbo-runtime files/prefetch.rs: abandon outstanding packed read-ahead on close. Native release may follow guest close. Loose files still wait.
- rbo-render-vulkan renderer.rs and capture.wgsl: reuse identical vertex/uniform uploads (up to 20 MiB extra retained CPU storage), still submit draws. Native canvas to unscaled target copies use GPU pixel lookup with CPU-generated indices. Other scaled cases keep readback.
- rbo-runtime profiling.rs and rbo-host-win32 gameplay_metrics.rs: four additional dispatch owners, opening_10s per continuous area visit, slow frame details for 1/1, 6/1 and 6/4. Linked costs belong to the outer dispatch. Stand still for ten seconds then exercise Magnum Break or Thunder Storm. Compare openings separately from full combat, update counts and slow frames.
- Static review against prior generated targets and original call bytes, Rust syntax and whitespace checks only. No build or gameplay run. Verify shader, captures, APS and frame lows on next dev update.

## Stage 6 Area 4 CPU dispatch, hitch attribution and EX3 local test

- In the separate Windows EX3 1.12.53 port, edited outputs/Native Source/ex3host.py for local combat. Re-rasterize the current queue when time remains before the 120 Hz deadline. Extra presentations reuse simulation state. EX3_FPS=120 restores the former pacing and EX3_FPS=60 retains the original 60 mode. Original host backup is local under out/manual-tests/ex3host-1.12.53-before-uncap.py.bak.
- rbo-recomp aot.rs and aot/block_dispatch.rs now select 27 local routines and 49 direct call pairs including all ten observed targets of 004470E0. Broaden forward edges in 004470E0 and 00446740, keep transform and update helpers local, and batch integer setup in six additional routines. Preserve slice accounting and guest return addresses.
- rbo-runtime machine.rs and profiling.rs plus rbo-host-win32 gameplay_metrics.rs split five dispatch owners from other_guest_ms. Timings include locally linked callees. Stage 6 Area 4 emits RBO_HITCH and RBO_OTHER for logged slow frames from 16 ms. Top three residual samples are raw nanoseconds, not whole-frame estimates.
- 21006070 maps to surface BltFast. rbo-render-vulkan renderer.rs and presentation.rs reuse horizontal sampling offsets and copy equal-width rows directly. RBO_BLIT logs scaled copies taking at least 2 ms, including readback time. A GPU wait can still occur.
- Checked Python and Rust syntax, static call targets and acyclic call graph against existing generated sources, online host edit marker counts, example copy offsets and git whitespace. No build, game launch, new tools or performance measurement. Validate EX3 pacing and Rebuilt behavior, APS, x87 equivalence and lows after user testing.

## Gameplay CPU and rendering work during Stage 6 Area 4

- `crates/rbo-recomp/src/aot.rs` and `aot/block_dispatch.rs` use the EX3 1.12.53 lift.py direct-edge approach for 15 selected routines. Link forward branches throughout small routines and within 64-byte windows in larger ones, loop self edges, and retain function-local dispatch on other jumps. Specialize one level of calls to selected script and transform entries. Batch 32-bit register moves with a scalar partial-budget path. Retain instruction counts, guest stack, slice stops, checkpoints and x87 operations.
- `crates/rbo-runtime/src/memory.rs` and `machine.rs` share checked page views for FOB context reads and entity traversal, reuse sort scratch across rows and share coincident sampling clocks. `profiling.rs` allocates the owner cache at initialization. `presentation.rs` groups visual queue stack reads with fallback and limits edge reads to rooms using them. These savings also apply during recovery. Existing 120 Hz debt handling already gates intermediate draws and remains in charge of pacing.
- `crates/rbo-render-vulkan/src/frontend.rs` rejects gameplay primitives outside one common logical viewport plane after all camera, overlay and aspect transforms, before texture lookup and queuing. Retain first-draw margin initialization.
- Checked Rust syntax with rustc AST output (rustfmt unavailable), whitespace with git diff --check and inspected prior generated routes for the 15 functions. Static checks only. No generation, compilation, gameplay tests or tool installation. Generated-code type checking, timing, x87 parity and visual acceptance pending the next user build.

## Stage 6 Area 4 script dispatch

- `rbo-runtime` (`memory.rs`, `machine.rs`) shares the page lookup for both FOB interpreter slots at the reviewed opcode prefixes `0x428ada` and `0x427b60`. Shared or quarantined pages retain the original checked reads. Opcode state, instruction accounting, x87 and the 120 APS scheduler are unchanged.
- Static review only. No new game build. The installed EX3 v1.12.53 trace stops at the title screen, so a matched gameplay comparison and the impact on frame times remain pending.

## Portable launcher download size

- Compress the embedded changelog with gzip and check the complete tester launcher after adding session helpers. Keep the existing download limit and preserve the full changelog.

## Compact launcher edition selector

- Shortened the options to Base and EX3 and expanded the version label. PowerShell syntax checked.

## Launcher game edition selector

- Added a visual-only Base Game and Expansion 3 (EX3) selector beside the dashboard version. The selector participates in the existing resize layout and defaults to Base Game. PowerShell syntax checked.

## Stage Select soft text shadow

- English INFORMATION bodies use a soft offset black shadow under the outline, clipped to the body crop with extra wrap margin. The original heading is untouched. Font Lab adds a matching shadow toggle, enabled in the INFORMATION profile, and retains compatibility with older JSON presets. No game build.

## Stage Select text height and shadow analysis

- Match visible MS_G24 capitals at about eight texels with a 12-texel cell. The original heading is outside the localized body crop. Stage 8 source measurements confirm dark low-alpha coverage extends below and between the original Japanese lines. Shadow kept out of this size adjustment. No game build.

## English text visual adjustments

- Reduced the INFORMATION body from 12 to 11 texels for a closer match to the heading. The English player-bubble outline is now zero. No new game build.

## English bubble and INFORMATION typography

- Use MS_G12 resized to the native 10-texel bubble, 110% intensity, 1-texel reinforced black outline and zero added tracking. For INFORMATION, MS_G24 remains at 12 texels with 125% intensity, zero tracking and a reinforced 1-texel outline. Wrap before atlas X 280 and clear the full original body separately. No new game build.

## Font Lab INFORMATION outline

- Use MS_G24 at 12 px and a one-texel radial outline in the Stage Select INFORMATION profile. Added an optional stronger black outline and backward-compatible JSON import. Font Lab only.

## Player bubble raster origin

- Match the native raster origin by adding both coordinate pairs and validate the complete destination inside the original locked bubble. The old guard rejected padded origins. Verified against the generated raster and cargo check with tests. No game build.

## English WIP Stage Select information

- vulkan_session.rs draws English briefings only for base chips 01 through 08 during Stage Select. The copy uses MS_G24 at 12 texels, checks two source signatures and keeps the original draw binding. The body crop is X 16 through 319 and Y 136 through 198. Invalidate cached copies when source textures change or release.
- Checked all eight body signatures and glyph layout against the local base resources. Cargo check with tests passed. No game build or visual test.

## Player bubble copied text

- The original 0043B820 copies catalog text into the bubble buffer before drawing. Match the complete copied CP932 string at the verified raster call instead of requiring the catalog pointer. Log the first successful MS_G24 draw. Cargo check passed. Visual verification pending.

## Font Lab title reference

- Set View Ranking as the default reference for Online title in tools/font_lab.html. Existing submenu and imported profile selections are preserved.

## English WIP player bubble styling

- Restored the Font Lab MS_G10 profile. player_dialogue.rs and title_settings.rs apply MS_G24 inside the existing player bubble surface in English WIP with stroke 1, spacing -2, width 100% and gain 115%. Require the original bubble raster caller, catalog pointer and exact text before changing pixels. No shared atlas replacement.
- Cargo check with tests passed. No game build. Visual confirmation pending.

## Tavern suffix, Font Lab and Stage Select inventory

- Increased the English lobby suffix inset by six texels. Changed the English player bubble preview in tools/font_lab.html and retained its MS_G10 Japanese reference. Inventoried the INFORMATION body of 29 Stage Select chips and drafted translations in reverse-engineering/LOCALIZATION.md. No runtime Stage Select or player-bubble changes.

## Tavern dialogue layout

- Render English WIP tavern dialogue at 24 px with a 3 px stroke. Fit the welcome in two lines using shorter copy and pad the count confirmation suffix. Checked original glyph bounds and cargo check with tests. Visual verification pending.

## English WIP tavern dialogue

- Added five English dialogue translations to the existing signature-checked LOBBY.IMG copy in vulkan_session.rs. DF_SOUW5_22W1200 from the original font slots uses 22 px height, 70% width, zero added spacing, 100% intensity and a 2.5 px coverage outline. The player count suffix is shared by the original count sprites. Geometry, headings and original-language rendering remain in the existing paths.
- Checked glyph coverage and bounds against the local original ETC.PAC. Cargo check with tests passed. No new game build. Visual verification pending.

## Font Lab negative spacing

- tools/font_lab.html accepts spacing from -10 to 10 px, including imported profiles. Preview bounds include overlapping glyphs and negative positions.

## Font Lab italic preview

- tools/font_lab.html uses fractional horizontal coverage per bitmap row before compositing the stroke. This preserves glyph advance and avoids rounding the whole row to an integer offset. No game build.

## Experimental OpenGL renderer

- Added OpenGL via the Windows WGL backend already present in wgpu. It shares drawing and presentation with Vulkan, reports its actual API in diagnostics, and requests GPU timestamps only when supported.
- Added the launcher choice and launch validation. Graphics API manifest revision 3 marks compatible development and portable builds. Older artifacts remain usable with their supported APIs.
- Offline Cargo type check and script parsing performed. Windows gameplay, compatibility across drivers and performance remain pending.

## CPU graphics and Stage 6 Area 4 after 0.2.97

- rbo-recomp/src/aot.rs and aot/block_dispatch.rs route ordinary intra-module jumps locally for 00446740, 0043AF10, 00447720, 00426D90, 00428AA0, 004470E0, 00445E10, 004460E0 and 00446000. These are measured source addresses, with graphics and FOB roles inferred from decoded calls. The 0043AF10 transform chain links seven registered math entries using the guest stack. Calls that suspend or leave the routine return to the outer driver. Single-instruction FOB fallthroughs link within 32-byte spans. Each linked block respects the remaining actions, stop and checkpoint.
- rbo-runtime/src/machine.rs batches two to eight register/immediate argument pushes using one checked guest stack span, with scalar fallback on budget, stack or permission failure. Existing x87 order and 120 APS scheduling retained.
- rbo-runtime/src/profiling.rs and rbo-host-win32/src/gameplay_metrics.rs use a lazy 4096-slot exact PC cache. RBO_FUNCTION mean_stride changes from 64 to 256. Linked work is attributed to its initiating dispatcher. Use wall times, FPS, lows and APS to compare builds. Raw sample totals and individual entry shares are not directly comparable.
- rbo-runtime/src/files.rs and files/prefetch.rs reuse partial cached prefixes and start bounded PAC read-ahead after a 16-byte or larger header read on a miss outside rollback tracking.
- Checked Rust syntax, whitespace, 621 prior generated blocks across nine modules, and seven call targets. Synthetic models checked stack order and boundary accounting. Added Rust regression cases for stack ordering, short budgets and owner cache collisions. Compilation, Rust test execution, x87 equivalence and gameplay results pending. No tools installed.

## Per-area CPU attribution and gameplay pacing

- rbo-recomp/src/aot.rs and init_runner.rs.txt supply exact dispatch PC to generated function ownership. Added 26 same-module forward edges in 00428AA0 (FOB context setup and operand branches). Each follows decoded Flow and link_block guards. Calls and indirect targets stay in dispatch.
- rbo-runtime/src/machine.rs, profiling.rs and lib.rs sample outer guest dispatches at a randomized mean stride of 64 with frame diagnostics. Count the gated gameplay update from 00436010 to its return at 00439533 inclusive of host waits. CMP supersedes XOR flags in the fused FOB prefix. 0043BEAE walks up to 64 links per checked batch within the existing slice and instruction budgets. No change to the x87 routines or the 120 APS gate.
- rbo-host-win32/src/gameplay_metrics.rs and callback_probe.rs emit RBO_FUNCTION at session end per stage/area, ranked by sampled nanoseconds (top 30). samples counts sampled dispatches, not whole calls. other_pct uses all unclassified samples including those below rank 30. estimated_other_ms apportions RBO_ENTRY other_guest_ms using that share. RBO_UPDATE measures wall time per logic update. RBO_SERVICE splits other services by PC and recognized request. RBO_WORK joins slow frames by total_updates and gives individual update durations, script operations, walked nodes, live slot visits, visible records and indexed draws. These are activity proxies, not unique sprite or effect identities. Cap gameplay yield deferral at three slices or 100 microseconds between handoffs, preserving focus and deadline checks.
- rbo-runtime/src/files.rs and files/prefetch.rs start bounded look-ahead on loose IMG opens outside rollback and reuse windows across seeks. rbo-host-win32/src/vulkan_session.rs warms four color conversion tables on a worker. Packed images use streaming reads. No speculative GPU resource creation.
- Checked all 26 forward destinations against local generated blocks, syntax via AST parsing, and whitespace. No build or gameplay run. Pending on-device comparison of profile overhead, CPU time, audio continuity, APS, slow frames and FPS lows in 1-1 and 6-4. No tool installation.


## Gameplay CPU dispatch and Stage 6 Area 4 hitches

- aot.rs links 60 forward jumps in stage_gameplay dependency 0044ace0 through the existing budget and checkpoint guard. Inputs and effects remain the decoded register, flag and memory operations. Semantic role unconfirmed. Calls and backward jumps still return to dispatch.
- profiling.rs, machine.rs and gameplay_metrics.rs split sampled linked entry times by PC range after the existing six graphics slots. RBO_HITCH joins Stage 6 Area 4 frames of at least 50 ms by total_updates. Laptop v0.2.965 had 214 such frames averaging 8.22 updates.
- Verified forward destinations against local generated blocks and checked whitespace. Build, differential execution and gameplay measurements pending.

## Standalone launcher and existing Portable folders

- Prefer a compatible Portable beside the installer over a remembered destination and load its settings. Manual launches offer Play and, for older versions, Update without starting a build. Explicit update targets retain priority.

## English WIP lettering and tavern commands

- Updated vulkan_session.rs for 68 skill labels, three LOBBY rows and the taller control note. title_settings.rs reuses keyboard pixels and clears both command columns. Recorded metrics in reverse-engineering/LOCALIZATION.md.
- Checked atlas rows, name table and cargo check --offline --locked -p rbo-host-win32. Passed. Visual comparison pending. No game build or launch.

## English name commands and tavern control note

- Added English WIP rendering for the name commands and control note.
  Documented atlas coordinates and the pending tavern menu draw path.
  Host type check passed. Visual validation pending. No game build.

## English skill lettering calibrated against Agi

- Restored Bash and adjusted the shared skill bitmap renderer. Recorded
  the metrics and retained the original HP artwork. Visual check pending.

## Online and submenu lettering

- Reduced Online width and shared its Latin styling across the three submenu labels in title_settings.rs. Documented row placement and extension steps in LOCALIZATION.md. Runtime and test targets type-checked. Player validation pending.

## Online outline calibration

- Matched the sampled Option navy and inset the lettering in title_settings.rs.
  Updated LOCALIZATION.md. In-game validation pending.

## Online title contrast

- Strengthened the bilingual Online strokes, white fill and navy outline in
  title_settings.rs. Recorded the parameters in LOCALIZATION.md. Visual
  comparison with Option pending.

## Online visual reference

- Recorded the selected Option comparison and remaining contrast differences in LOCALIZATION.md.

## Typography reference for translators

- Updated LOCALIZATION.md and linked the current reference from the Swordman pilot. Checked title and skill metrics against the renderer. Online visual validation pending.

## Online title lettering

- Adjusted width, lean and subtitle spacing in title_settings.rs. Average
  Latin glyph coverage before applying the rounded outline. In-game
  comparison against View Ranking is pending.

## Online label proportions

- Widen the bilingual title row, space its Latin letters and retain partial
  glyph coverage in title_settings.rs. In-game comparison pending.

## Builder progress and remaining time

- scripts/rbo_builder.ps1 estimates progress from recent successful jobs
  and scripts/builder_job.ps1 reports compilation phases. Completion requires
  a successful result. Checked script parsing and simulated elapsed times.
  Visual validation pending.

## Bilingual Online title row

- Retired the Option preview hook and restored Online with compact English
  spacing and the original inactive tint. Player comparison pending.

## Online preview draw fix

- Draw the Ranking preview from the original Exit slot before moving Exit
  down. Runtime and recompiler checks passed. No game build.

## View Ranking preview on the Online row

- Redraw the original ranking atlas region at the Online position with
  Online selection tint. Keep the existing Online action and submenu.
  Runtime and recompiler checks passed. Visual comparison pending.

## Online typography comparison plan

- Recorded the temporary View Ranking comparison for Online and its
  follow-up labels in the localization inventory.

## Translation guidelines and editor roadmap

- Documented the validated Agi comparison, native asset guidelines for
  five UI areas, and the planned workflow for community translation packs.

## Agi preview alignment

- Shifted the Bash comparison label one texel right and down in vulkan_session.rs after comparing stroke sampling at 1.875x. Host check and manual in-game comparison tracked separately.

## Bash atlas lettering trial

- vulkan_session.rs uses loaded C_CREATE01 letters for English Bash with
  adjusted slant and height. Falls back to the font if unavailable. Checked
  atlas coordinates and host types. In-game validation pending.

## English skill labels for all classes

- Mapped the three Japanese skill atlases in the native renderer with the
  original 12 px font and HP artwork. Checked glyphs, widths and host code.
  In-game visual validation pending. No game build.

## Native HP lettering

- In crates/rbo-host-win32/src/vulkan_session.rs, reuse HP from the loaded
  Japanese skill atlas for English Inc. HP Recovery. Exclude the adjacent
  kanji below the P bowl. Checked source bounds and locked host compilation.
  Player comparison pending. No game build or resource changes.

## Swordman HP recovery pilot

- crates/rbo-host-win32/src/vulkan_session.rs now shares the 12 px Bash
  renderer with Inc. HP Recovery (atlas row 256) in offline English WIP.
  Verified glyph indexes and spacing against the original ETC.PAC, ending
  at pen x=147 within 256 texels. Locked host check passed. No build or
  game launch. HP appearance still needs player comparison.

## English Bash weight and alignment

- Strengthen the original 12 px glyphs, widen the black outline and lower Bash one texel to align with HP. In-game validation pending.

## Bash spacing and outline

- Trim empty glyph columns and add a one-texel dark outline to English
  Bash at the existing 12-texel cell height. Host check passed. Visual
  validation pending. No game build.

## Original font for English Bash

- Reuse the loaded DF_SOUW5_12 glyphs for Bash at 12 texels per cell.
  If the font is unavailable, keep the original skill draw. Host check
  passed. In-game appearance pending. No game build.

## Bash texture format compatibility

- Accept the original atlas signature after 16-bit or 32-bit upload,
  accounting for per-channel quantization. Log the first matching UV
  region and whether the atlas passed. Latest run used English WIP and
  Vulkan. In-game result awaits validation. No game build.

## In-game Bash localization pilot

- Vulkan and D3D11 draw an independent 12-texel Bash label only for
  English WIP, with original Japanese texture and UV guards. The launcher
  forwards the setting without enabling loose resources. Other skills,
  legacy D3D9 and online confirmation keep original labels.
- Host cargo check, PowerShell syntax and diff checks passed. In-game
  appearance and the guarded substitution await manual validation.
  No game build.

## Remove the Swordman launcher guide

- Removed the guide from Settings at the user's request. Retained the game
  language selector. In-game translation is pending. No game build.

## English WIP Swordman launcher guide

- Settings offers the nine Swordman names as readable launcher text in
  English WIP. Original and in-game assets remain intact. Parser check
  passed. DPI and visual layout await manual validation. No game build.

## Keep original resources for both language preferences

- Both launcher runners now select the original resource layer, including
  the Japanese Caution. English WIP persists as a preference for future
  translations. PowerShell syntax checked. No game build.

## Original and English WIP resource settings

- Added language selection in the launcher and forwarded it through the
  development and portable runners to the existing resource policy.
- Catalogued 1686 indexed or loose resources. Individual string and
  sprite-region mapping and font attribution are still pending.
- PowerShell parser and diff checks passed. No game build or UI launch.

## Gameplay object transforms and attribution outside Vulkan Present

- rbo-numeric-x87/src/lib.rs specializes unchanged basis rows in the
  verified 3x3 and 4x4 products. Keep ordered x87 fallback for signed
  zero and round-down and execute the final status-producing store.
- rbo-recomp/src/aot.rs checks the complete 0040F7B5 through 0040F8AC
  body. rbo-runtime/src/machine.rs groups up to four vertices per matrix
  and links groups within the original slice. Staged results preserve
  depth, rounding, clip branches and fallback for aliases and checkpoints.
- rbo-runtime/src/profiling.rs and the Win32 callback_probe.rs and
  gameplay_metrics.rs split RBO_COST by outer drive phase. RBO_ENTRY
  times six inclusive dispatch entries within guest time at area entry
  and then every 17 frames with RBO_FRAME_DIAGNOSTICS=1. Use RBO_PROFILE_GPU=1
  for GPU timing. Slow frames include the longest phase entry. Residual
  includes driver overhead and services spanning a presentation boundary.
- Win32 vulkan_session.rs avoids cloning and replaying mapped live
  texture pixels. Readbacks and probe replies keep their full payloads.
  rbo-render-vulkan/src/renderer.rs combines final scene encoding and
  composition in one submission, retaining scene writes on acquisition
  failure. Deferred submission time now falls inside composition.
- Locked library rerun with two test threads passed 502 tests with 30
  ignored. One initial lobby test failed in parallel and passed alone
  and on rerun. The separate reviewed dispatch test also passed.
- Tests cover mixed clipped vertices against separate blocks, x87
  rounding, phase boundaries, texture locks, offscreen GPU readback,
  timestamps and reviewed generated dispatch syntax. No game build,
  gameplay run, new tools or persistent configuration changes. The
  effect on FPS, APS and the 186 ms entry gap requires a fresh trace.

## Native transforms and main thread profiling

- Specialize exact affine translation in the native x87 4x4 kernel.
  Keep ordered fallback for signed-zero hazards and round-down.
- Check one span per eight or four XY offsets. Link repeated 0044690B
  blocks within the original slice and checkpoint limits.
- Vulkan selects mip zero and point sampling at integral 1:1 alignment.
  Keep linear filtering for scaling and bezel artwork.
- RBO_MAIN reports wall and thread CPU ms, cycles and time inside and
  outside Vulkan renderer present including flush. Windows CPU time is
  coarse. GPU timestamps overlap wall time. RBO_FRAME adds Stage 1 Area 1,
  cycles and present ns (-1 unavailable).
- Locked library tests passed (314 passed, 26 ignored) plus five host
  metrics tests. No game build or live run. FPS, lows and APS pending.

## Gameplay GPU frame timing and transform misses

- machine.rs and profiling.rs bypass vertex and affine caches after
  0.62% and 0% reuse in the v0.2.965 trace. Keep exact 4x4 reuse.
- renderer.rs and modern.rs sum timestamp pairs for gameplay commands
  and composition every 120 eligible frames. vulkan_session.rs and
  session_metrics.rs supply Stage and Area. Skip incomplete samples
  above 255 batches. Queue uploads and CPU presentation are outside the sum.
- Runtime tests passed (234, 21 ignored), renderer suite passed (52)
  and an additional two-submission offscreen readback test passed.
  Host check passed. Live gameplay measurements pending.

## Gameplay transform reuse and presentation

- machine.rs and profiling.rs cache exact vertex and matrix operands,
  x87 control and status, and report attempts and hits by kernel.
- Vulkan renderer.rs reuses presentation bindings and consecutive uniform
  data and services callbacks with one poll per submission.
- run_current_test.ps1 enables GPU profiling for logged development
  Vulkan sessions by default. Set RBO_PROFILE_GPU=0 to opt out.
- 234 runtime and 51 renderer tests passed, 21 ignored. Host check and
  PowerShell parsing passed. Gameplay timings and cache hit rates pending.

## CPU transformation inputs and Vulkan presentation profiling

- In machine.rs, gather vertex operands directly from checked source and
  matrix spans and decode padded affine matrices in three-word rows.
  Preserve ordered x87 arithmetic and fixed-step scheduling.
- In renderer.rs, share pipeline slots across consecutive batches with
  the same pipeline key. With RBO_PROFILE_GPU=1, report timestamp support
  and sample CPU acquisition, composition/submission and present call time
  every 120 playable presentations. GPU timestamps cover draw batches only.
- Library tests passed (233 runtime, 51 renderer, 21 ignored). Gameplay
  timings and real window presentation measurements remain pending.

## Standalone setup input recovery

- Recover a missing setup input such as the launcher from the current
  installer's payload into the installation staging directory. Verify
  the recovered file against the package manifest before installation.
- Checked PowerShell syntax and exercised extraction and missing-entry
  handling with a synthetic payload. Windows tester validation is pending.

## Vulkan draw batch preparation

- Record each compatible draw batch while packing its vertices. Reuse the
  recorded range for bindings and render submission, and avoid cloning
  pipeline and binding handles for draws already in the batch.
- Preserve draw order, state barriers, and the gameplay tick schedule.
  Gameplay performance after this change is pending.

## Gameplay CPU submission and GPU sampling

- Archived v0.2.949 Stage 1 Area 1 measured 147.15 FPS average,
  58.08 FPS 1% low, and 119.92 APS average. The longer v0.2.931
  Stage 8 Areas 1â€“5 sample measured 128.02â€“154.78 FPS average and
  70.90â€“97.83 FPS 1% low.
- Avoid redundant Vulkan pipeline and viewport changes within a
  render pass and bind the packed vertex buffer once per pass.
  Original draw ranges, order, and render state remain in use.
- Set `RBO_PROFILE_GPU=1` to sample Vulkan gameplay GPU execution
  on supported adapters, at most once per 120 draw submissions.
  Read the timestamps asynchronously. These samples report GPU
  batch time separately from the existing CPU encode and submit metric.
- No game build was generated. In-game GPU timing, FPS gains, and
  the post-change 1% low are pending.

## Generated Cargo lock preparation

- Resolve the standalone dependency graph offline on both cached build
  paths before invoking Cargo with a locked graph. Development snapshots
  receive the resolved lockfile. Existing generated files can be reused.

## Recompilation cache and installer startup

- Keep the developer title-frame workspace stable and reuse generated
  source while the original executable, generator and lockfile match.
  Retained builds still receive independent copies.
- Keep the Portable compiler's source paths, vendored dependencies,
  generated project and Cargo target in a local build cache protected by
  a job lock. Reuse verified installed game data and the prepared opening
  in place. Development Portable packaging already reuses the prepared
  opening after checking the original movie hash.
- Extract the launcher and its UI files first. Defer compiler, toolchain
  and vendor extraction until the user starts Build. The installer still
  copies its embedded ZIP to disk before reading it.
- Added phase timings and verified cache hits, deferred extraction, and
  script syntax with synthetic inputs. The optimization level is unchanged.
  No full build was generated, so end-to-end speedup and gameplay timing
  have not been measured.

## Detected GPU names in Settings

- List active PCI graphics adapters reported by Windows. One detected
  adapter produces one selectable entry. Automatic remains a fallback
  when enumeration yields no compatible entries.
- Save the selected PCI vendor and device IDs. Vulkan and Direct3D 11
  look up the selected model explicitly and fall back to their default
  adapter if it is unavailable. Preserve older GPU preferences.

## Launcher graphics adapter preference

- Settings provides Automatic, Integrated GPU, and Dedicated GPU.
  Development and Portable launchers pass the saved preference to the
  native renderer. Vulkan uses its power preference and Direct3D 11
  uses DXGI adapter preference where available.
- Direct3D 9 keeps its default adapter. Existing settings default to
  Automatic and release logs keep their existing privacy policy.

## Resizable launcher and build diagnostics

- Show complete, selectable build errors in the scrollable Status area
  below View Logs. The progress row shows a short failure status, and
  View Logs opens the failed build's log folder.
- Enable resizing from the launcher frame. Scale and lay out the artwork,
  actions, folders, news, and progress cards within the available client
  area. Center the layout on very wide displays.
- Validated launcher initialization and control bounds at 820Ã—640 and
  1600Ã—940 without opening a window.

## Unlabeled Windows installers and update actions

- Publish Release uploads the versioned Windows installer without a GitHub
  label. Removed labels from the existing v0.2.91, v0.2.92, and v0.2.94
  assets without replacing their files.
- Check for Updates only checks for releases. The primary Update action
  downloads, verifies and opens setup for the existing installation.
- Previously shipped launchers still contain their original label check
  and browser fallback. Running a newer setup against the existing
  folder installs the new launcher and preserves UserData.

## Builder release notes editor

- The Publish Release dialog accepts Markdown notes for the selected
  installer. Blank notes use the development changelog. The Builder
  passes custom notes through a UTF-8 job file.

## In-place update compatibility

- Publish the canonical versioned installer filename with the display
  label required by installed launchers through v0.2.94. The new launcher
  accepts a versioned installer with a SHA-256 digest regardless of label.
- The new update action downloads and verifies the installer, or reports
  the missing metadata or installation folder inside the launcher.

## Standalone launcher missing after extraction

- A tester's v0.2.92 build result identifies the missing input as the
  extracted `app/RBO-Rebuilt.exe`. The published local package contains
  the manifest-matching launcher.
- Keep each installer extraction under
  `%LOCALAPPDATA%\RBO-Rebuilt\Setup\Sessions` and check for the launcher
  immediately after extraction. Cleanup is limited to the current
  installer session's plain directory.
- PowerShell parsing and the package launcher hash were verified.
  Tester-side validation remains pending. No release was generated.

## Standalone build log directory

- Standalone setup now writes new build logs to
  `%LOCALAPPDATA%\RBO-Rebuilt\BuildJobs`. Existing logs remain accessible
  at their original location. Portable build logs stay in `UserData\BuildJobs`.

## Standalone release staging diagnostics

- Two users reported an incomplete temporary-path error at 90% on v0.2.92.
  The existing local installer contains every bundled manifest entry.
  The cropped messages do not identify the failing file.
- Stage and verify package inputs and prepare the opening before compiling,
  so the post-compilation step no longer copies inputs from the installer
  extraction directory. Missing inputs identify the package file and path.
  The build job records the failed phase and the full error.
- The post-demonstration ranking change and the text localization audit
  are pending while the release issue is investigated.

## Directional widescreen terrain and Egg Picky reveal

- Stage 4 Area 4 and the right edge of Stage 6 Area 2 now repeat the
  source tile in its original direction. The bridge planks and steps
  keep the direction of their texture coordinates across the join.
- The opening left extension in Stage 4 Area 5 follows the projection
  from world X zero while the scenery is still near the camera. Changes
  to the combat bound no longer remove that extension prematurely.
- Stage 2 Area 2 uses an eased opacity ramp across 48 source pixels
  as the actor enters the original view. The reveal still follows the
  projected sprite and the original attack and movement script.
- Visual validation of the joins and the Egg Picky reveal is pending.
  No game build was generated.

## Native stencil masking for overlapping boss layers

- Vulkan and Direct3D 11 now execute the original queued stencil
  comparison and mask-writing operations. Source `411270` clears the
  stencil to `0xff` through `40F1B0`, and `411B2D` writes the mask with
  a saturating decrement. Depth-only clears preserve the mask.
- Modern targets use a depth/stencil attachment. Confirmed online media
  expects the same successful stencil clear as the live renderer.
- GPU coverage checks that a later pillar draw respects the foreground
  mask at 4:3 and native 16:9 on both backends. The original Deviace
  attack still needs visual validation in Stage 5 Area 6. No game build
  was generated.

## Native widescreen Stage 4 and Stage 6 edges

- Routed Stage 4 Areas 4 and 7 and Stage 6 Area 2 through the original
  scenery edge extension on either side. Stage 4 Area 5 extends only
  the opening left edge. The displayed camera bounds determine the
  side, and moving combat limits do not qualify as opening left edges.
- The Deviace pillar overlap in Stage 5 Area 6 is visible in both
  aspect ratios. Located the original attack script and sound cue.
  The exact draw that needs an ordering or depth correction remains
  unresolved.
- Added runtime coverage for both approach directions and for the
  moving left bound. Visual verification is pending.

## Stage 2 actor visibility and Stage 3 cave exit

- Start the Stage 2 Area 2 actor fade farther from the final right
  camera boundary at X 6144. The threshold covers the logged camera
  position at X 5444 while keeping the left side unrestricted.
- Scope the Stage 3 Area 3 right-side landscape strip to the exit
  section at X 13824. Allow coverage as the original camera approaches
  the cave, including the logged position at X 13200.
- Added regression coverage for both logged camera positions. In-game
  visibility and cave seam validation remain pending.

## Widescreen cave seams and Stage 2 presentation

- Limited the Stage 2 Area 2 actor cutoff to the final right boundary
  observed at world X 6144. The render-only fade spans 24 source pixels
  as partially visible actors enter the classic view.
- Applied a 1.10 render scale around the walk plane in Stage 2 Areas 8
  and 9. Scenery strips use the same scale as their source layers.
- Limited the Stage 3 Areas 3 and 8 right-side strips to the original
  right camera limit. The room's live right limit, camera X, zoom
  offset and focal length determine eligibility in source pixels.
- Passed targeted runtime and renderer tests. The in-game reveal, seam
  continuity and scale need visual validation. No game build was generated.

## Ranking bands and Stage 2â€“3 widescreen edges

- The two 640Ã—48 ranking bands come from the loop at `452490` and
  share queue return address `4525FD`. Corrected the previous attribution
  to `452728` and `4527DD`, which widened the ranking heading and logo.
- Applied the source scenery extension used in Stage 1 to the sand on the
  left of Stage 2 Area 8, the cave on the right of Stage 3 Areas 3 and 8,
  and the temple on the left of Stage 3 Area 9. The strips mirror nearby
  original texels at their existing scale.
- In Stage 2 Area 2, skip tagged actor draws entirely beyond the original
  right edge at submission. Actors can appear when their projected quad
  intersects the original view. The radar, actor scripts, level lengths,
  camera and collision are unchanged. The exact reveal moment still
  requires an in-game test.
- Passed 11 runtime presentation tests and 49 renderer tests, including
  GPU pixel checks at both ends of both ranking bands. No game executable
  or release package was generated.

## Native widescreen ranking bands and Stage 1 scenery

- Widened the two View Ranking bands identified at queue return addresses
  `452728` and `4527DD`. The ranking layout retains its original proportions.
- Tagged Stage 1 scenery from queue return address `401C7E` in the runtime.
  The renderer can continue flat and atlas-cropped terrain layers using
  their original texture samples and scale at the Area 3 left edge and
  Area 6 right edge. The source camera and gameplay state are untouched.
- Passed all 48 renderer tests, the targeted runtime presentation checks,
  and `cargo check --locked -p rbo-host-win32`. In-game visual validation is
  pending. No game executable or release package was generated.

## Builder public repository routing

- Update Github Repo pushes source and documentation to `D4rkFl4sh/RBO-Rebuilt` without packaging game files.
- Portables created or refreshed by the Builder check the same public Releases channel as standalone releases. New packages use anonymous update checks.

The linked archive contains entries 1â€“273 covering the reference audit, translation experiments, host services, startup, title, controls and early Start Game investigations through December 1, 2026. Entries from December 10 onward follow in full.

[Full historical record in the private archive](https://github.com/D4rkFl4sh/RBO-Native/blob/820509c73d3522c7b4dfa772b8b2d831d3031a99/docs/development/CHANGELOG.md)

## 2026-12-10 â€” 274: Avoid constructing an x87 error on successful reads

- Updated `X87State::top_bits` in `crates/rbo-runtime/src/x87.rs` to construct
  the existing empty-stack error only on failure. Successful reads return the
  same value from the top of the x87 stack.
- The Stage 8 Area 2 stack capture attributed 271 of 290 Windows heap samples
  to this function. Verified the one-line source change and the SHA-256 of the
  existing selected runtime. No build or gameplay run was performed.
- The APS impact remains to be measured after updating the developer build.

## 2026-12-10 â€” 275: Capture individual gameplay frame intervals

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

## 2026-12-10 â€” 276: Write live diagnostics on a background thread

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

## 2026-12-10 â€” 277: Reuse checked output spans for x87 matrices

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

## 2026-12-10 â€” 278: Avoid copying x87 stack for a vertex transform

- Stage 8 Area 2 had six guest-dispatch stacks among ten samples in the
  slowest combat frames. Four samples included guest memory work. The
  sampled vertex path included its ordered x87 products. Driver activity
  and a host sleep also appeared, so the tail has no single established cause.
- Updated `machine.rs` and `x87.rs` to validate vertex operands up front,
  preserve only status for a possible scalar fallback, and store three
  results directly into the already checked destination. Kept the original
  operations, order, and extended-precision depth comparison.
- The vertex kernel median improved by 1.3â€“2.0% across two alternating
  synthetic runs. Output and status matched. General memory fast paths and
  an alternative two-row batch were discarded after mixed-case regressions.
  The runtime suite passed 161 tests, with one existing ignored test.
- No game build. The selected executable hash remained unchanged.
  A new gameplay capture will measure the effect against 53.54 APS 1% low.

## 2026-12-10 â€” 279: Prepare Windows source and signed local update staging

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

- In 0.1.26 run menu-20261211-140734-6e1c43ac, lines 778â€“812, the slow 10.012 s interval averaged 57.828 FPS and 96.380 APS with 37.517 at the 1% low for both. Ordered dot attempts rose from 26.711M to 47.940M across nearby CPU reports. Draw requests rose from 156,856 to 277,464 and measured Vulkan CPU encode/submit from 153.041 to 172.399 ms across nearby renderer reports. 0040F825 was the largest sampled AOT block, followed by 00410590, 004101D0 and 0040F7B5. Report windows are not perfectly aligned and give no GPU execution times.
- Group 0040F866 and 0040F889 within the reviewed 0040F825 block. In crates/rbo-recomp/src/aot.rs, retain the original depth pop, loop branch and signature-checked fallback. In crates/rbo-runtime/src/machine.rs and x87.rs and crates/rbo-numeric-x87/src/lib.rs, validate disjoint writes, read the translation words together and share one loaded origin and one x87 setup. Keep order, rounding per axis, sticky exceptions, guest counters and the scalar alias and error behavior. Discarded the alternative matrix product kernel after it benchmarked slower.
- In crates/rbo-runtime/src/projection_stress.rs, compare individual and paired stores across 240 cases with varying x87 modes and seven fallback cases. 206 tests passed, 11 ignored. bench_paired_offsets reported 142.38 vs 61.21 ns per vertex on this PC, 13 alternating measured trials of 50,000 vertices per path. Validated the AOT layout against the existing generated block. No game build, and the selected game executable hash is unchanged. Gameplay FPS/APS gains are unmeasured.

## 2026-12-11 - 297: Reuse live frame record lookups in the Stage 6 slowdown

- In 0.1.27 run menu-20261211-142806-87872cc4, lines 826â€“868, the low interval averaged 58.216 FPS and 93.665 APS with 39.219 APS at the 1% low. The nearby AOT sample ranked frame record head 0045CAB6 first, followed by projection 0040F825 and affine matrix 00410590. The neighboring recovery reported 25.731M ordered dot attempts and 112,059 source draw requests, compared with 34.883M and 262,284 near the low. CPU Vulkan encode/submit was 179.624 ms in the low report versus 159.861 ms in the recovery. Report windows are independent and include no GPU execution timings.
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

## 2026-12-11 â€” On-demand guest memory growth

- Raised the guest memory mapping limit from 128 MiB to 2 GiB. The x86 allocator keeps its initial 64 MiB arena and maps additional arenas on demand while preserving freed-block quarantine and reuse.
- Updated `crates/rbo-runtime/src/machine.rs` and `crates/rbo-runtime/src/memory.rs`. The runtime suite passed with 182 tests and 13 ignored. The heap regression test covers growth, release, reuse and rejection of a request beyond the budget.
- Gameplay near the limit and host process RAM usage remain unmeasured. The runtime change will take effect with the next game build.

## 2026-12-11 â€” Graphics image budget

- Added a 512 MiB image allocation budget to Vulkan and Direct3D 11 in the renderer. The check covers tracked textures, color and depth targets, and presentation images before creation.
- Renderer cargo check passed. Driver allocations and physical VRAM residency remain outside this budget. Gameplay at the limit remains untested.

## 2026-12-11 â€” Versioned log folders

- Added the installed core version to new developer and portable session folder names in the two runners and their shared session helper.
- Verified PowerShell syntax and sample folder names for both runners, missing versions, and unsafe characters. No game run was needed for this check.

## 2026-12-11 â€” Stage 6 projection and stage initialization timing

- Reviewed the Stage 6 Area 4 interval with a 39.452 APS 1% low and the overlapping AOT samples. Moved the source projection depth pop into the checked paired x87 path and reused the validated record base during the initialization-heavy record scan in the runtime.
- Added per-initialization file, graphics, audio, other service and outside-service timings to the Win32 session metrics. Those buckets describe host service wall time and the remaining initialization interval.
- Runtime and Win32 library tests passed. The release fixture compared 500.26 ns scalar with 96.65 ns for paired source projection on this machine. This comparison does not measure the gain over the previous build or identify the slowest full-stage initialization subphase. No game build was created.

## 2026-12-11 â€” Process and graphics budgets

- Added a 6 GiB private commit limit for interactive Windows game sessions using a process memory job limit. The process budget module logs whether Windows accepted it and preserves startup when an enclosing job prevents assignment. The x86 guest mapping budget remains 2 GiB.
- Increased the Vulkan and Direct3D 11 tracked image budget to 1 GiB. Added process peak commit and working-set fields and a memory sample at gameplay initialization completion.
- The historical 3.52 GiB observation came from a Direct3D 11 session. The available counters cannot attribute the temporary allocation, so no speculative fix was applied. Win32 library tests passed (108 passed, 1 ignored). The job limit and historical spike remain unverified in live gameplay. No game build was generated.

## 2026-12-11 â€” Restore lower memory budgets

- Set the interactive Windows process commit limit to 2 GiB in process_budget.rs and the shared Vulkan and Direct3D 11 image budget to 512 MiB in the renderer crate.
- Host and renderer cargo check passed. No gameplay build or simulation changes were made.

## 2026-12-11 â€” Parallel host texture decoding and Vulkan frame preparation

- Split large host RGB-to-RGBA texture conversions into independent row ranges for Vulkan and Direct3D 11. This applies to upload preparation in vulkan_session.rs and keeps the guest resource decoder untouched.
- Overlapped large Vulkan vertex packing with pipeline and uniform preparation in renderer.rs. Both stages preserve the command order, and device submissions stay on the render thread. The worker is optional and the serial path handles small workloads or a failed thread start.
- Host and renderer library tests passed (152 passed, 1 ignored), including a padded, odd-sized texture and a large ordered batch. No gameplay executable was built and the frame-time and APS impact remain unmeasured.

## 2026-12-11 â€” Stage 6 Area 4 frame pacing follow-up

- The lowest ten-second slice of the 0.1.291 session reached 34.444 APS at the 1% low. The overlapping profile showed more source draws and recurring AOT projection and transform blocks. The log did not count render worker launches or identify per-frame wait sites.
- Restored single-pass Vulkan frame preparation in renderer.rs to avoid thread startup and a pre-scan during gameplay. Preserved parallel texture conversion used during stage loading.
- In machine.rs, propagated just the carry flag from the projection loop pointer increment because the following DEC replaces its other arithmetic flags. Extended the existing QPC frame trace to Stage 6 Area 4 in gameplay_metrics.rs.
- Runtime, Win32 and renderer tests passed, and gameplay metrics passed again after the trace selector change. No gameplay build was made. Load and frame-pacing changes still need a repeated run.

## 2026-12-11 â€” Tester shutdown and Direct3D 11 memory diagnosis

- Routed live power broadcasts to the native window procedure in callback_probe.rs. The existing live registered-message fallback covers Mambo's C16F in current source.
- In threads.rs, retain native handles until worker exit even after guest handle closure, make worker waits interruptible, and join workers during shutdown before cleaning up audio and taking exclusive ownership of the VM. Added a regression test for a blocked worker whose guest handle was already closed.
- Reviewed AÃ±aÃ±a's Stage 5 Direct3D 11 session. The large private commit samples recur around scene initialization. Added DXGI local/nonlocal usage and budget plus process and renderer memory samples on the first successful presentation of a loaded scene. Historical measurements do not identify the allocation source.
- Win32 and renderer library tests passed (153 passed, 1 ignored). Live reproduction on testers' machines remains pending. No game build was generated.

## 2026-12-11 â€” Tester Git discovery

- Updated github_testing.ps1 to find Git for Windows in registered and standard install paths as well as PATH and the existing bundled fallback. The private SSH update channel still requires Git on the client.
- Verified script syntax and local Git discovery. No portable build or channel publication was performed.

## 2026-12-11 â€” Portable GitHub update client

- Package Git and its license under Updater/Git for GitHub-enrolled portables. The packager accepts an extracted MinGit distribution through RBO_PORTABLE_GIT_ROOT.
- Prefer the bundled client in the private SSH updater and preserve signed patch validation. Updated the portable readme and tester dialog.
- With Git removed from PATH, a temporary portable fixture selected its bundled client and initialized a bare repository. Existing portable copies need the new updater files once. No releases or repository access changes were made.

## 2026-12-11 â€” Desktop Builder Git discovery

- Resolve Git through the Builder PowerShell environment and pass the distribution root to build_portable.py. This avoids relying on Python to enumerate WindowsApps from the desktop Builder process.
- Created and verified the 0.1.292 Portable with Git absent from PATH, using the selected game build. Character export was skipped. No release was published.

## 2026-12-11 â€” Developer Portable update Git

- Developer Portable publishing now resolves Git from the verified Portable and scopes its environment changes to publication. Tester SSH keys and patch verification remain unchanged.
- Updated and verified the local 0.1.292 Portable without Git in PATH. Exercised the publishing preflight with the push stubbed out. No release was created and no files were pushed.

## 2026-12-11 â€” Builder action for an existing Portable

- When Create Portable build is selected for an existing package, rbo_builder.ps1 switches to Update Portable build and asks for a second click before starting publication. builder_job.ps1 also rejects the conflicting mode with a direct message before running the packager.
- Refreshed and verified the local 0.1.293 Portable using the selected build. Verified 471 package files and unchanged UserData hashes. Archived both update bases locally. No publication was performed.

### 2026-12-11 â€” Separate portable tester SSH identity
- scripts/build_portable.py validates an optional ignored .updates/testing/shared_ed25519 against the designated tester public key before packaging. Keep this key read-only and restricted to the updates repository. Anyone holding the package can extract it. Revocation affects every shared copy.
- scripts/github_testing.ps1 and scripts/tester_dialog.ps1 use an ACL-protected local copy separate from the developer and per-device identities. Legacy packages retain enrollment.
- Checked mismatch rejection, synthetic matching key validation and two local identity loads with a disposable Ed25519 pair. The requested private counterpart was unavailable. No live GitHub authentication, packaging or publication.

### 2026-12-11 â€” One-click GitHub updates
- scripts/tester_dialog.ps1 starts the existing async update on opening, with retry and no SSH key UI. scripts/github_testing.ps1 uses provisioned or existing identities only. scripts/build_portable.py updates package instructions.
- Parsed both scripts and refreshed local Portable 0.1.2931 with the same runtime. Verification passed for 471 files. Shared private key still absent. No publication or visual test.

### 2026-12-11 â€” GitHub updater status visibility
- scripts/tester_dialog.ps1 separates the heading and status by 10 logical pixels to prevent clipping. The retry button remains below the status.
- Parsed the script, refreshed and verified the local Portable and compared script hashes. Visual confirmation remains manual.

### 2026-12-11 â€” Require shared tester enrollment
- scripts/builder_job.ps1 checks the GitHub channel and shared key before portable jobs. scripts/build_portable.py rejects missing shared credentials for GitHub packages. Development-only jobs are unaffected.
- Checked PowerShell syntax and Python missing-key rejection. No builds or publication. The developer must provision the tester private counterpart once.

### 2026-12-11 â€” Confirm before downloading updates
- scripts/github_testing.ps1 fetches metadata using a partial Git fetch. scripts/tester_update.ps1 checks the signed version and waits for consent. scripts/tester_dialog.ps1 prompts and reports check/download failures.
- Parsed scripts, checked numeric version order and cancellation, verified live signed GitHub metadata for 0.1.2931 with installation declined. No build, installation or visual test.

### 2026-12-11 â€” New shared tester identity
- Generated a dedicated Ed25519 pair under ignored .updates/testing and updated the public key pins in scripts/build_portable.py and scripts/github_testing.ps1. Developer credentials unchanged.
- Verified Builder key matching, PowerShell parsing and Git exclusions. Read-only registration on the updates repository is pending. No build or publication.

### 2026-12-11 â€” Private updater migration from Builder
- scripts/rbo_builder.ps1 and scripts/builder_job.ps1 add Create Updater Patch, isolated from game builds and publication. scripts/create_updater_patch.py packages current updater scripts, existing updater executable, shared tester identity, channel policy and public verification key. Optional Git comes from the inventoried developer Portable.
- scripts/install_updater_patch.ps1 validates hashes and base, takes the session lock and updates only updater and launcher files plus their inventory with rollback. Extract separately and run Actualizar-Launcher.cmd with the launcher closed. Keep the ZIP and extracted directory private.
- Builder dependency and syntax checks passed. Synthetic migration rejected a missing Git runtime and passed two installs preserving a mock save and version. No actual ZIP, build, publication, UI run or migration of a real Portable.

### 2026-12-11 â€” View Ranking persistence and diagnostics
- scripts/run_current_test.ps1 and scripts/ranking_profile.ps1 recover the latest normally completed base ranking on first use, then persist an independent development profile on clean exits only. Validate size and header, skip identical snapshots and retain a previous copy. No automatic merging or transfer to testers.
- crates/rbo-host-win32/src/ranking.rs avoids rewriting unchanged rankings and syncs a sibling temporary file before replacement. Added a regression test for read-only close and blocked staging. session_metrics.rs labels scene 3 as view_ranking.
- Verified recovery from 0.1.291 with a temporary profile, unchanged timestamp, incomplete seed rejection and SHA-256 equality. Historical faults 00451440 and 00452010 already have source intervals in the current title-frame profile. No build or game run. Rust tests, navigation, record replay and return to title still require validation.

### 2026-12-11 â€” View Ranking / Character Stats portrait lookup
- Both 0.1.295 sessions entered scene 10. The 21:09 run stopped at wsprintfA caller 0044EE6A with swordman_m. The 21:10 run returned to title and exited normally. Corrected the scene label in session_metrics.rs.
- services.rs recognizes the exact portrait template with bounded input, destination and overlap checks. Added regression coverage for all 14 original names, output length, terminator, cdecl and invalid inputs.
- Compared the logged template and all names against the original table read-only. Rust parsing and diff checks passed. No build, compiled tests or live validation.

### 2026-12-11 â€” View Ranking top replay and preview
- The 0.1.296 failure at 0042350D came from 004308F0 via 00433B60. The next export calls 00434980 for TARankingTop.sim. Reviewed SaveData references and the original writers read-only. AreaRecordTime and SystemData write calls are in general shutdown, outside this export.
- crates/rbo-runtime/src/replay_saves.rs accepts exactly TARankingTop.sav and TARankingTop.sim through the existing bounded local replay service. Added CreateFileA contract tests in services.rs and a local round-trip test in crates/rbo-host-win32/src/replay_saves.rs.
- scripts/replay_profile.py and character_profile.py preserve both verified revisions under a separate index. run_current_test.ps1 skips publishing the pair after abnormal exit. portable_runner.ps1 backs up the preview alongside the existing save under UserData.
- Temporary profile CLI tests with copied replay data passed restore, replacement, missing preview, interrupted session, corruption and isolation from numbered slot exports. PowerShell and Rust parsing and diff checks passed. No builds, Rust test execution, portable refresh or gameplay validation.

### 2026-12-12 â€” Loading work and ranking replay measurements
- Baseline 0.1.297 Vulkan 1280x960: normal exit, both top files matched the profile by SHA-256. Two replay launches returned to View Ranking. Title to tavern took 4804.634 ms (2877.617 graphics services), stage select to Stage 1 took 6220.291 ms (4831.861 graphics services). A 1457.734 ms tavern presentation gap has no confirmed UI action. Ranking replay launches averaged 6173.916 ms. Stage 1 area 4 low APS was 55.238, worst full window 47.091.
- vulkan_session.rs delays empty texture uploads until needed, specializes the six reviewed formats and reuses CPU pixel storage. renderer.rs reuses matching Vulkan images only with exclusive ownership. memory.rs initializes mapped data before zeroing the tail. No gameplay or original asset changes.
- callback_probe.rs and session_metrics.rs add texture service timing for initialization and tavern gaps. aot.rs observes the checked 00439756 ranking call. Separate ranking-origin replays from normal area samples, and add bounded Stage 1 area 4 traces in gameplay_metrics.rs. summarize_performance.py and tests/unit/test_performance_summary.py include initialization, texture timings and slowest full intervals.
- Nine Python summary tests passed. Reprocessed the baseline in memory with zero invalid records. Independent formula checks covered all 16-bit values and 32-bit channel sweeps. Rust syntax checked only. No build, live performance claim or visual validation.

### 2026-12-12 â€” Stage 1 loading and projection follow-up
- Compared two Vulkan 1280x960 sessions labeled 0.1.297 (executable SHA-256 prefixes 17725e1c and f042ff06). Title to tavern 4804.634 to 2714.705 ms, tavern to stage select 63.425 to 39.582 ms, stage select to gameplay 6220.291 to 2658.319 ms. The separate tavern stall (1457.734 to 596.738 ms) cannot be assigned to a particular character action.
- Area 4 low FPS/APS 50.373/55.238 to 47.746/72.033 over different durations. The worst current full window had 37 single-update frames of 601 and sampled blocks including 0040F825 and 00410590. Only the latest run has frame traces here. These samples do not isolate a single cause.
- crates/rbo-host-win32/src/vulkan_session.rs coalesces consecutive pre-residency texture edits until surface switch, scene boundary or first bind. Preserve each validated CPU shadow, immediate resident updates and 2048x1024 recognition. Extended the lock test for repeated edits and release. crates/rbo-numeric-x87/src/lib.rs avoids clearing unused temporary x87 save storage in paired projections, offsets and matrix rows. Save/restore and arithmetic instructions unchanged.
- Nine Python performance summary tests passed and rustfmt parsed both files. No build, Rust test execution or game launch. Repeat the same route to measure the new changes and check textures and first-frame pacing.

### 2026-12-12 â€” Texture shadow indexing and keyboard scan
- Compared Vulkan 1280x960 runs 0.1.297 (f042ff06) and 0.1.298 (07bf6228). Title to tavern 2714.705 to 2150.420 ms, internal tavern presentation gap 596.738 to 436.437 ms, tavern to stage select 39.582 to 39.392 ms, stage select to Stage 1 2658.319 to 2080.080 ms. The internal gap does not identify the character action.
- Area 4 low FPS/APS 47.746/72.033 to 48.501/79.266. Single-update frames 47/5137 to 22/3631. Areas 1-3 regressed in both lows. Worst full Area 4 window 61.033 low APS. Sampled 00437162 is a repeated input scan, not proof of the sole cause.
- crates/rbo-runtime/src/memory.rs inserts into sorted mappings, looks up the texture shadow by binary search and rebuilds only the affected page index suffix for its lifetime. Added full-index equivalence tests. crates/rbo-runtime/src/machine.rs borrows the checked keyboard state span only within one inactive scan with a per-key fallback. Added pressed-key and fragmented table coverage.
- Nine Python summary tests passed. Independent randomized indexing model matched full reconstruction for 4000 operations. Both Rust files parsed with rustfmt. Rust tests and actual timing remain pending. No build or game launch. Repeat the same route with logging enabled.

### 2026-12-12 â€” Stage 1 texture verification and matrix guards
- Compared Vulkan 1280x960 0.1.298 (07bf6228) with 0.1.2981 (4f7d741d, normal exit). Title to tavern 2150.420 to 2210.868 ms, tavern gap 436.437 to 415.580 ms, tavern to stage select 39.392 to 45.284 ms, Stage 1 load 2080.080 to 1968.177 ms. Tavern graphics work fell but file services and time outside services rose.
- Area 4 low FPS/APS 48.501/79.266 to 47.091/61.136. Single-update frames 22/3631 to 62/3501, with 57 in the fourth 600-frame window. The worst interval reached 51.878 low APS. Nearby CPU samples include 00410590 and 004101D0. Sampling does not establish the cause of the regression.
- crates/rbo-runtime/src/memory.rs and services.rs plus crates/rbo-host-win32/src/vulkan_session.rs share the computed SHA-256 for a live texture lock. Invalidate on mutable spans, bulk writes, mapping and removal. Keep length, readback and digest checks. Added mutation and remapping tests. crates/rbo-numeric-x87/src/lib.rs reduces matrix operand and index checks without reordering numeric operations. Added guard tests.
- Nine Python summary tests passed. Independent checks covered 65536 index pairs and 1536 operand boundary cases. Rust syntax and diff checks passed. No compilation, Rust test execution or game launch. Measure next run for load duration and combat pacing, including possible write-path overhead.

### 2026-12-12 â€” Laptop Stage 1 profiling and legacy portable log names
- Laptop-tester 01:22:30 and 01:26:53 used the same 0.1.2982 runtime (8f02dd8e), settings and D3D11 1280x960, both normal exits. Stage 1 took 6072.578/6377.936 ms; outside measured services 5605.764/5968.877 ms. Area 4 low FPS/APS 35.317/35.592 and 31.175/31.254. Desktop reference 0.1.2981 Vulkan differs in hardware, version and backend. The laptop has no per-frame trace for this fight.
- Repeated slow intervals put 00410590, 00410430 and 004101D0 among the leading sampled blocks. crates/rbo-runtime/src/machine.rs shares the checked affine input path, skips decoding padding and reduces plan guards. Inlined plan handling through crates/rbo-runtime/src/x87.rs and crates/rbo-numeric-x87/src/lib.rs to expose fixed operands to the compiler. Numeric order unchanged.
- scripts/build_portable.py includes a compatibility hook in the portable UI for older runners that still emit unversioned run folders. Uses the current session manifest version and updates last-result.path on exit. No installed files changed.
- Parsed the generated UI and exercised its isolated helper under Windows PowerShell on synthetic data (old-session guard, version insertion, pointer, idempotence). Nine Python summary tests, 256 operand indices and 1000 padding comparisons passed. Rust syntax and diff checks passed. No build, publication or game launch. Repeat on the same laptop to measure impact.

### 2026-12-12 â€” Separate Stage 1 initialization from gameplay profiling
- Laptop-tester 0.1.2982 runs 01:22 and 01:26 left 5605.764/5968.877 ms outside timed services. Request construction computes SHA-256 before suspension for 9181 texture unlocks per run. The rolling ten-second samples include 00412531 but overlap other scenes and exclude request construction. Neither cost can be assigned an exact share retroactively.
- crates/rbo-runtime/src/memory.rs reuses SHA-256 chaining state only after exact comparison of consecutive 8 KiB blocks, retaining up to 512 KiB of previous pixels plus state. Added whole-digest equivalence cases. machine.rs reads the validated 00412531 frame once and keeps source channel tables, aliases, permissions and the scalar tail intact.
- crates/rbo-runtime/src/profiling.rs, machine.rs and crates/rbo-host-win32/src/callback_probe.rs add init_blocks, init_sha256 and init_driver scoped to the outer INIT/INITIALIZED checkpoints. Hash time is included in execution, not additive. Yields are timed separately. Counts and sampled block durations are diagnostic, not exclusive elapsed time.
- Independent models matched 960 full SHA-256 references and 1000 stack layouts. Nine Python summary tests, Rust parsing and diff checks passed. No build, Rust test execution or game launch. Compare next laptop log for actual prefix reuse, hashing cost, execution and yield times, and any timing overhead.

### 2026-12-12 â€” Laptop 0.1.2983 package and Stage 1 pixel conversion
- All three D3D11 1280x960 sessions had the same 8f02dd8e runtime as 0.1.2982. The 01:44 portable job used the 01:18 development selection. No isolated init profiles were available. Stage 1 loads were 5726.817, 5753.860, 6745.734 and 6997.660 ms (last log has two). The unclassified portion was 93.89% of total initialization. Nearby rolling samples repeatedly show 00412531, without isolating its share.
- crates/rbo-runtime/src/channel_table.rs batches the checked scalar pixel argument stores and final table lookup/store. crates/rbo-recomp/src/aot.rs emits the two paths under reviewed byte checks, retaining the original call and scalar fallback. Added tests for registers, stack, branch, pixel output and budget. scripts/rbo_builder.ps1 clarifies that portable updates use the selected executable.
- Rust and PowerShell parsing, diff checks and nine Python summary tests passed. Independent checks matched 5000 randomized argument and pixel cases and the generated block instruction counts. No build, Rust test run, game launch or publication. Next measurement requires a freshly compiled development executable followed by a portable update with a newer version.

### 2026-12-12 â€” Laptop 0.1.2984: live texture verification
- Laptop-tester 02:14:59 D3D11 1280x960 exited normally. Runtime c570f423 matches both selected and portable executables, replacing 8f02dd8e. One Stage 1 load took 3548.884 ms versus 6306.018 ms across four previous loads. SHA-256 took 2443.071 of 3544.367 ms initialization (9181 requests); tavern 1570.520 of 2630.561 ms.
- crates/rbo-runtime/src/memory.rs, services.rs and machine.rs support a temporary exact byte snapshot of an explicitly marked local lock, redacted from debug and excluded from serialization. crates/rbo-host-win32/src/vulkan_session.rs and callback_probe.rs route and verify this request only for live modern textures up to 1 MiB. Keep ownership, size and complete byte comparisons. Readbacks, landscape recognition, large textures, legacy and reference paths retain hashes. Added init_texture_snapshot copy timing; comparison time is included in unlock services.
- Added Rust test for changes at first, middle and last byte, recovery and stale unlock. Nine Python summary tests passed; rustfmt parsed all five files and diff checks passed. No Rust compilation, test execution, launch or publication. Compare next laptop run for copy/verification time, retained hashes, total loads and visual results.

### 2026-12-12 â€” Laptop 0.1.2985 loading and Stage 1 Area 4
- Compared D3D11 1280x960 runs at 02:35 and 02:40 (3de607b6) with 0.1.2984 (c570f423). Title to tavern fell from 2698.668 to 1068.442/1222.796 ms. The matching 49-create, 2319-lock character frame gap fell from 742.214 to 161.838/206.372 ms. This proxy excludes menu navigation but lacks explicit confirmation and ready events. Stage 1 fell from 3548.884 to 1177.282/1438.718 ms. Hash time fell from 2443.071 to 15.746/21.111 ms.
- Extended reviewed row conversion for constant RGB and indexed color with explicit alpha in crates/rbo-runtime/src/machine.rs and channel_table.rs. Retained scalar tail and checked fallbacks. Added byte guard in crates/rbo-recomp/src/aot.rs. Added tavern texture-to-present timing independent of the 100 ms threshold in crates/rbo-host-win32/src/callback_probe.rs and session_metrics.rs.
- The longer session reached Area 5. Area 4 averaged 54.264 FPS and 80.989 APS with both lows at 30.709. Nearby CPU profiles highlighted 004101D0 and 00410590. Grouped successful diagnostic counts per matrix in machine.rs and crates/rbo-runtime/src/profiling.rs without changing math. No equivalent Area 4 baseline or measured speedup for this change.
- Rustfmt parsed six files. Nine Python summary tests passed. Checked image digest, dispatch targets, instruction counts and 1000 randomized rows in an independent model. Added Rust tests for alpha, fallback and profiler counts. No compilation, Rust test execution, launch or publication. Next compare the same three loads, transparency and full Area 4 on the laptop after a manual rebuild.

### 2026-12-12 â€” Gameplay APS and ordered matrix operations
- Focus on gameplay stability. Laptop 0.1.2985 Stage 1 Area 4 recorded 30.709 APS global 1% low and 22.237 in a slow window. Nearby samples include 004101D0 and 00410590. Temperature and CPU frequency were not measured, so the profile does not isolate thermal effects.
- crates/rbo-recomp/src/aot.rs emits local fixed operand plans for the checked 004101D0, 00410590 and 00410430 routines. crates/rbo-runtime/src/machine.rs and x87.rs forward the plans. crates/rbo-numeric-x87/src/lib.rs uses direct literal displacements into the checked local inputs on x86-64, avoiding 512 or 216 bytes of expanded operand pairs per matrix. Kept the ordered arithmetic, virtual status, dynamic path and guest fallbacks. No changes to loading, simulation cadence or rendering.
- Rustfmt parsed the four sources. An independent check using all three selected local plans and 1000 random input arrays per plan matched ordered input words. Added Rust tests for direct versus gathered result bits and status under different precision, rounding and sticky flags. No compilation, Rust test run or game launch. Performance is unmeasured. Next compare full Area 4 sessions on each machine separately, recording thermal conditions where available.

### 2026-12-12 â€” Desktop 0.1.2986 Stage 8 gameplay
- Local 03:09:08 Vulkan RTX 3050 session ended normally. Across 482.523 measured seconds, 28947 presents and 57617 updates gave 59.991 FPS and 119.408 APS. Area APS lows in order were 57.475, 65.192, 79.912, 60.437, 82.157, 78.712, 61.080 and 92.741. Area 2 had 35 one-update and 2377 two-update intervals. Recomputing the slowest 25 rates reproduced 46.137 FPS and 65.192 APS.
- Repeated sampled CPU blocks in Stage 8 included 0045CAB6, 00437162 and 0045F936. In crates/rbo-runtime/src/machine.rs grouped adjacent record and keyboard reads, retaining per-access paths for fragmented mappings. In that file and crates/rbo-recomp/src/aot.rs added byte-guarded timer argument and entry batches at 0045F936 and 0045F9C0. Actual clock reads, comparisons, branches and update cadence are preserved. crates/rbo-host-win32/src/gameplay_metrics.rs now counts intervals with zero, one, two and three or more updates per area without expanding frame tracing.
- Rustfmt parsed all three files. Diff checks and nine Python summary tests passed. 1000 randomized local x86 emulations matched an independent timer model for register, stack, clock and branch effects. Added Rust tests for these paths, fallback cases, split key codes and update bins. No compilation, Rust tests or game launch. Sampling cannot attribute individual slow frames to these blocks. Repeat Stage 8 on the same PC and compare areas 1, 2, 4 and 7.

### 2026-12-12 â€” Laptop gameplay projection and angle setup
- Laptop 0.1.2987 Direct3D 11, Stage 4 Area 5 averaged 59.524 APS with 31.700 APS low. Stage 5 Area 2 reached 25.605 APS low. Slow windows repeatedly sampled 0040F825 and 004109E0. Samples identify candidates, not exclusive causes or measured savings.
- crates/rbo-recomp/src/aot.rs checks source signatures for both prefixes. crates/rbo-runtime/src/machine.rs and x87.rs share the checked projection inputs and keep the binary32 intermediate local, preserving the depth pop, x87 flags, operand order and guest budget. Exact signed zero stores bypass general conversion. crates/rbo-runtime/src/rotation.rs reuses up to 32 rotation results per machine keyed by exact angles, scale, control and status. Destination, residual stack, matrix writes and affine call are retained. Original paths remain available for rejected guards.
- Added differential and fallback tests in crates/rbo-runtime/src/projection_stress.rs, rotation.rs and x87.rs. Rustfmt parsed all five sources, tracked diff checks and nine Python summary tests passed. Verified both signatures and compared isolated x86 emulation with independent models for 500 rotation setups and 1000 projection cases with power-of-two divisors. These checks did not execute the new Rust paths. No compilation or launch. Regenerate AOT in the next manual dev build. Compare laptop 4-5, 5-2 and 5-4 using the same settings and verify animation and projection visually.

### 2026-12-12 â€” Seven gameplay hotspots from Laptop-tester 0.1.2987
- crates/rbo-numeric-x87/src/lib.rs and crates/rbo-runtime/src/x87.rs share x87 setup within 0040F825 projection/translation and 0040F7B5 vertex/depth calculations. Keep binary32 intermediate stores and extended depth comparison. At 004101D0, a compile-time operand check and exact affine column guards permit three known +0 results outside round-down. Preserve the final C1-producing store.
- crates/rbo-runtime/src/rotation.rs keys 004109E0 by angles, scale and control, merging the generated condition flags and sticky exceptions with live guest status. 004108CD batches the forward 16-word copy and stack preparation. crates/rbo-runtime/src/machine.rs groups 00410430 padded row copies and 0047010C stack/return handling. crates/rbo-recomp/src/aot.rs guards the reviewed ranges. Added coverage in rotation.rs, crates/rbo-runtime/src/projection_stress.rs and numeric tests.
- Offline type checks and 217 library tests passed (13 ignored). The nine Python summary tests passed. Verified 300 affine copies and 300 rotation preparations via local x86 emulation. Isolated optimized CPU test harness, nine batches of 100000 calls per measurement. Projection took 96â€“99 vs 78â€“80 ns, vertex 90â€“94 vs 69â€“70 ns. Eligible affine 4x4 took 28â€“29 vs 27 ns (two comparisons in opposite orders). Synthetic medians on the desktop are not gameplay gains. Temporary harness removed automatically.
- No game executable, Portable or release generated. Recompile the development AOT before the next manual run. Check laptop Stage 4 Area 5 and Stage 5 Areas 2 and 4 for presentation, mean rates and 1% lows.

## 2026-12-12 â€” Gameplay fixed timestep

- Reviewed the original counter gates. The QPC path advances one period and rebases to the current sample when more than another interval remains. The multimedia timer has a similar late reset.
- crates/rbo-recomp/src/aot.rs verifies the base wrapper and scene-zero dispatch hashes and inserts a gate at 0043253A. crates/rbo-runtime/src/machine.rs owns the per-machine state in the new crates/rbo-runtime/src/fixed_step.rs.
- Gameplay and demonstration share the pause-adjusted input sample for 120 Hz input and simulation and 60 Hz drawing. Retain fractional counter units, coalesce missed draws, cap debt at nine whole steps and permit a due draw after eight steps or earlier under sustained overload. Rebase on gaps above 250 ms. Keep other scenes, explicit transition draws, nonstandard rates and legacy clock fallback on original timing.
- Verified image hashes and call targets, offline runtime and recomp type checks, runtime suite (203 passed, 13 ignored), then all four focused tests including a new display deadline test. Synthetic clock tests cover 15â€“144 Hz polling and overload. No game build or run. Recompile development AOT and validate timing, inputs, focus, replay sync and Stage 6 Area 4 lows in gameplay.

## 2026-12-12 â€” Correct QPC units and uncap scene-zero presentation

- crates/rbo-runtime/src/machine.rs caches the successful QueryPerformanceFrequency reply. crates/rbo-runtime/src/fixed_step.rs uses this full denominator instead of the truncated 0045F7A8 timer period. Retain 120 Hz input and logic, bounded catch-up and focus suspension. Permit presentation without a step and remove the 60 Hz software gate in gameplay and demonstrations. No interpolation.
- Record cumulative fixed_step diagnostics every ten source seconds and on scene exit. pending is outstanding whole steps after servicing a tick, peak_pending is the high-water mark, recovered counts retired debt and discarded includes gap_discarded and abandoned debt. crates/rbo-host-win32/src/callback_probe.rs flushes the last scene before diagnostics close.
- Offline host check passed. Runtime library tests passed (205 passed, 13 ignored), including simulated 15â€“240 Hz, a service-reply fixture with a separate timer period, backlog recovery and clock gaps. No game build or live run. Verify actual rates and rendering side effects in gameplay. Existing per-present low APS may include legitimate zero-update frames at high FPS.

## 2026-12-12 â€” Update interval lows and Stage 6 Area 4 vertex offsets

- crates/rbo-recomp/src/aot.rs and crates/rbo-runtime/src/machine.rs timestamp original gated logic calls in live diagnostics. crates/rbo-host-win32/src/callback_probe.rs consumes timestamps at the next main drive suspension. session_metrics.rs and gameplay_metrics.rs in the same directory now compute the slowest 1% mean from consecutive update intervals (aps_basis=update_interval), excluding boundary gaps. Keep throughput, frame traces and FPS independent. Per-update jitter includes delayed calls even if catch-up preserves average throughput.
- The 13:48 PC trace showed recurring 0044690B samples during combat. The generator checks the nine-instruction loop digest. Machine and crates/rbo-runtime/src/x87.rs reuse a bounded paired x87 kernel with scalar fallback, preserving stores, branch, flags and budget. Checked the selected image digest and instruction count.
- Offline runtime suite 206 passed, 14 ignored. Host metrics and low-rate tests 16 passed, Python summary tests 9 passed, host and recompiler checks passed. Explicit isolated optimized library benchmark (three runs per path, 200000 vertices each) median 100.88 to 47.66 ns per vertex including fixture writes. No gameplay speedup inferred. No game or Portable built. Recompile dev AOT before testing in Stage 6 Area 4. Older per-present APS lows are not comparable.

## 2026-12-12 â€” Scene-wide fixed timestep and system-managed memory

- crates/rbo-runtime/src/fixed_step.rs and crates/rbo-recomp/src/aot.rs cover the 24 verified timer return sites in scenes 0, 2, 3, 4, 6, 7, 10 and 11. Keep scene 8 logos and scene 9 opening on source timing. Reset on scene changes, preserve transition draws and log scene IDs. The standard 120 Hz QPC path uses uncapped drawing. Legacy clock and nonstandard speed fallback remain.
- Removed the Windows private commit job (rbo-host-win32 Cargo.toml, src/lib.rs, callback_probe.rs and removed process_budget.rs), artificial guest aggregate byte ceiling (rbo-runtime memory.rs and machine.rs), and image quota scans (rbo-render-vulkan lib.rs, renderer.rs, d3d11/mod.rs). Retain x86 address checks, page-index tags, texture validation and device limits.
- Host session_metrics.rs, gameplay_metrics.rs and low_rate.rs record low_1pct_fps_ge_100 and frames_at_or_below_60fps. Reference PC goal is at least 100 FPS at the 1% low with 120 APS. Tester goal is zero frames at or below 60 FPS. Previous PC Stage 6 Area 4 trace recorded 364 such frames out of 17715.
- Verified the source dispatch digest and timer call addresses. Offline checks passed for the host and recompiler. Passed 206 runtime tests (14 ignored) plus the new memory accounting test, 17 host metric tests, 43 renderer tests and 9 Python summary tests. No game build or live measurements. Recompile the dev AOT and validate timing and memory on PC and tester devices.

## 2026-12-12 â€” Stage 7 missing target and combat dispatch

- Registered the missing 004342A0 interval in crates/rbo-recomp/src/start_scene_ranges.rs. The original increment and tail jump to 004341F0 now lower through the normal generator.
- crates/rbo-recomp/src/aot.rs links 31 same-function edges in the 0043BE90 list scan, 00428AA0 and 00427B60 dispatch paths and 0040F7A0 vertex transform. The scan loops without recursion. Indirect destinations, the destroyed-context check and source ticks remain intact. Outlined scalar fallbacks for matrix, projection, depth and conversion kernels.
- crates/rbo-runtime/src/machine.rs preserves action limits, stops and checkpoints on linked jumps and packs adjacent conversion frame stores. Profiling now attributes a linked chain to the entry dispatch.
- Offline library suites passed (208 runtime, 17 numeric, 9 recompiler). The separate reviewed_dispatch_paths test passed syntax and metadata-only type checks for nine generated routines against the read-only reference. No game build or gameplay test. Recompile locally, verify Stage 7 Area 9 and compare Stage 6 Area 4 frame and update lows on the same hardware.

## 2026-12-12 â€” Private repository refresh

Updated README.md, AGENTS.md, CHANGELOG.md, compatibility, research, decision and development documentation. English summaries link to the original records. Preserved checkpoint scores. Verified private visibility and inspected tracked paths. View Ranking and replay checks remain pending. No release or game build was created.

## 2026-12-12 â€” Stage 7 coverage and combat CPU paths

- Confirmed the failing 0.2.0 executable lacks 004342A0. The source already registers that interval. Added source signature and caller checks in crates/rbo-recomp/src/aot.rs and a nonblocking stale-package warning in scripts/build_portable.py.
- Linked angle normalization and vertex loop continuations. Added checked matrix template copy and rotation completion in crates/rbo-runtime/src/rotation.rs. In crates/rbo-runtime/src/machine.rs, combined matrix arguments and return reads and simplified x87 conversion flags. Retained scalar fallbacks and slice boundaries.
- Passed 210 runtime, 17 numeric and 9 recompiler unit tests plus a separate reference code generation and metadata check. Checked the warning against the old manifest and an in-memory corrected list. No new game build. Retest Stage 7 Area 10 and compare Area 7 lows on the affected laptop after recompilation.

## 2026-12-12 â€” Gallery refresh and startup checks

- README.md and docs/media now show the supplied 1080p gallery and leave language and contributor statistics to GitHub.
- scripts/run_current_test.ps1 and scripts/verify_opening.py reuse the original movie digest within a launch and cache the prepared AVI check against file identity, timestamps, size and expected digest. Executable checks remain unchanged.
- scripts/session_process.ps1 and scripts/portable_runner.ps1 collect hardware diagnostics concurrently with the process. Verified redirected output, successful exit and the hardware report with a synthetic Windows PowerShell session.
- Local prepared video check including interpreter startup measured 1833 ms on first verification and 82 ms on repeat. A same-size edit with restored modification time was rejected. README media links checked. End-to-end startup remains unmeasured.

## 2026-12-12 â€” Development launcher startup and first-frame timing

- The development runner prepares controls and profiles in one hidden Python process while copying and verifying ranking data. It waits for the worker before launch and before releasing the session lock. Up to four workers write independent gallery session copies. History selection, backups, checksums and durable writes remain in place.
- With logging enabled, startup-timing.json separates launcher preparation and the remaining wait. Native startup metrics measure graphics adapter initialization and elapsed session time through the first scene presentation. These intervals overlap.
- Local isolated comparison with copied profiles, existing history and ranking copy plus both SHA-256 checks measured 1324/1275/1448 ms before and 640/668/941 ms after. All 39 session output hashes matched. Six profile tests passed and Windows PowerShell parsed the runner. No game build or live launch. Full click-to-visible timing and portable performance remain unverified.

## 2026-12-13 â€” Development launcher exit code 1

- Restored the UTF-8 header of scripts/run_current_test.ps1. Its corrupted prefix prevented Windows PowerShell from binding SettingsFile before diagnostics started. Added a parameter-block regression check to scripts/rbo_launcher.ps1 -ValidateOnly.
- Windows PowerShell recognized SettingsFile after the fix and launcher validation passed. An isolated preflight using the selected 0.2.12 manifest and copied profiles reached the launch boundary with exit code 0 using the standard Windows PowerShell module path. An initial Python-spawned test lacked Get-FileHash on its inherited module path. No build, game execution or gameplay validation.

## 2026-12-13 â€” First presentation and ranking reads

- The 0.2.12 development session at 00:02:43 recorded 1173 ms in the runner and 5132.996 ms from native session start to the first presentation. The latter includes 5067.762 ms before scene initialization, including 181.572 ms in renderer setup. Presentation does not prove visibility during a fade.
- scripts/prepare_session.py overlaps independent character, gallery and replay groups. Three isolated comparisons per variant (copied profiles, actual read-only history, ranking copy and checks) measured median 599 vs 508 ms with 39 matching output hashes. Six profile tests passed. Windows PowerShell preflight reached the launch boundary in 920 ms using isolated profiles.
- crates/rbo-host-win32/src/ranking.rs now retains a read-only handle and reads requested ranges until the first edit. Valid startup at 00430E70 requests only 2788 of 146696852 bytes. A separate warm Python I/O comparison measured median 50.315 vs 0.247 ms with identical index bytes. This is not a measurement of the new native runtime. Added a first-edit preservation test.
- crates/rbo-host-win32/src/callback_probe.rs and crates/rbo-runtime/src/profiling.rs separate pre-scene guest, yield and host-service timings and snapshot sampled blocks. The main pre-scene delay still needs attribution. Diff checks passed. Rustfmt was unavailable. No compilation, native tests or game launch performed.

## 2026-12-13 â€” Experimental in-game Settings menu

- The live title now inserts Settings between View Ranking and Exit. Confirm opens a page with Back to Title as its sole action. It returns to the title with Settings selected. The title's attract timer is held while the page is open.
- crates/rbo-runtime/src/title_settings.rs adds the labels to the existing title text texture through the original font rasterizer. It reuses the current title background, selection tint, input handling and confirmation sound.
- crates/rbo-recomp/src/aot.rs checks the five reviewed source routines before emitting the title hooks. The original executable and assets are read-only inputs.
- Cargo check passed for rbo-runtime and rbo-recomp. Focused tests passed for cursor order, entering and leaving the page, and emission of hooks and branch targets against the reference executable. The game executable was not rebuilt or run. Visual validation remains pending.

## 2026-12-13 â€” Black screen in the Settings title build

- The 0.2.2 session at 14:05:14 initialized the title twice without reaching a successful title presentation. The demonstration between those attempts was presented and the session exited normally.
- The extra Settings label reused the footer drawing instructions with the wrong guest stack depth. The shared cleanup removed two arguments from the earlier background draw on both passes. crates/rbo-runtime/src/title_settings.rs now reserves those eight bytes before reentering the footer draw so that the second pass preserves the original stack layout.
- The focused runtime test passed with a regression assertion for both cleanup passes. Diff validation passed. No game build was generated. The title still needs visual validation after rebuilding.

## 2026-12-13 â€” Settings title label styling

- The Settings label now uses a bilingual layout with the existing game font and the same fourth-row spacing as the title menu. The Settings and Back to Title labels are drawn with condensed italic lettering, a dark navy outline, and the title selection fade.
- The focused runtime test verifies that all outline and fill passes restore the original guest stack, and that cursor and confirmation behavior still work. No game build was generated. The artwork match remains subject to visual validation.

## 2026-12-13 â€” Precomposed Settings label sprites

- The original font rasterizer supplies glyphs during title initialization. Reviewed hook 0040EC1B shades each new label and bakes its navy outline into the existing alpha-capable title texture before the original Unlock. The version row and texture padding remain intact.
- Settings and Back to Title now issue one textured quad each. The previous multiple draw passes for the outline were removed. The labels retain bilingual layout, condensed dimensions, italic slant and title selection tint.
- Runtime tests passed for pixel output, transparency, pitch padding and menu navigation. The source verification test checks the raster hook and its title callers. No game build was generated. Exact visual matching is pending an in-game comparison.

## 2026-12-13 â€” Settings proportions against View Ranking

- Adjusted the precomposed Settings sprite using the supplied title screenshot. Its English portion now uses three quarters of the glyph row height and shares the Japanese label baseline. Reduced horizontal scale and slant. Rounded the two-pixel outline and shifted the colors toward the title's blue and white palette.
- The same English styling applies to Back to Title. Runtime sprite and navigation tests passed. No game build was produced. The updated sprite still needs an in-game visual comparison.

## 2026-12-13 â€” Title text slant

- Increased the Settings and Back to Title sprite shear to a top-to-bottom displacement of 26 percent of the glyph height, keeping the sprite centered. The angle is estimated from the title screenshot. Font identity across the name-entry and title artwork has not been established.
- Diff validation passed. No game build was generated.

## 2026-12-13 â€” Settings title sprite spacing

- Packed the original name-entry glyphs into a taller region of the existing title texture with proportional spacing and a two-texel outline. Kept the previous layout for other atlas sizes.
- Checked a selected-state preview against View Ranking using the original font data. Runtime sampling and alignment still need in-game verification. No build generated.

## 2026-12-13 â€” Settings title scale

- Increased the compact Settings quad from 89 by 17 to 97 by 19 logical pixels around the same center. Compared the preview with View Ranking and Exit. No build or in-game test.

## 2026-12-13 â€” In-game Settings follow-up

- Recorded the prototype, screenshot comparison and open design decisions for editable options in [In-game Settings](IN_GAME_SETTINGS.md). The latest screenshots show both selection states and remaining visual differences.
- Documentation only. Relative links and whitespace checked. No build or game test performed.

## 2026-12-13 â€” Planned in-game Settings options

- Updated [In-game Settings](IN_GAME_SETTINGS.md) with the approved options. Volume has separate Master, SFX and Music controls. Input configuration covers three players. Graphics API changes require restarting the game.
- Documentation only. Checked the option list and diff whitespace.

## 2026-12-13 â€” Laptop power and DPI notifications

- The 0.2.13 laptop sessions at 13:09:51 and 13:11:34 stopped on WM_POWERBROADCAST (PBT_APMPOWERSTATUSCHANGE). The 02:45:12 fullscreen session stopped on WM_DPICHANGED.
- crates/rbo-host-win32/src/callback_probe.rs now keeps those live notifications on the native path. The queued message keeps its ID and scalar WPARAM with a placeholder LPARAM for the guest. Dispatch uses the captured native MSG. The native window procedure delegates both messages to Windows without entering the x86 callback or applying a DPI-suggested resize.
- The 13:12:49 battery run recorded Stage 6 Area 4 at 42.07 FPS and 93.46 APS on average. The 1% lows were 9.69 FPS and 14.64 APS. A slow ten-second interval averaged 13.55 FPS and 52.50 APS, while D3D11 CPU encoding and submission took 61.03 ms in a nearby 10.06-second profile window. The sampled AOT hotspots include 00428D2C, 00427B60, 0043BE90 and matrix operations. These samples do not measure GPU time or establish the complete CPU time distribution.
- The battery run spent 18.38 of 23.38 seconds in pre-scene host services. The slowest individual service recorded was DirectSoundBuffer::Play at 812.80 ms. This is a separate startup finding.
- Checked diff whitespace. No build generated. Power transitions and fullscreen device geometry still need in-game verification.

## 2026-12-13 â€” Battery gameplay hot paths and audio service timing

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

## 2026-12-13 â€” Reduce execution overhead in Stage 6 combat paths

- In rbo-recomp/src/aot.rs, link additional reviewed FOB instruction sequences directly, inline small dispatch and angle-normalization blocks, and specialize single-instruction fallthroughs. Keep instruction ticks, slice exits, checkpoints, indirect targets and the destroyed-context check.
- At 0043BEAE, reuse the head and next link on the verified back edge. Preserve guest tick accounting, read order on cold entry and resumed slices, and the original sequence of list writes.
- In rbo-runtime/src/memory.rs, use one checked page lookup for 16-bit and 32-bit reads on clean single-region pages. The general reader handles shared pages, quarantine, mapping errors and page crossings.
- At 0040F7B5, specialize the native vertex kernel with the ordered operand plan from the checked source bytes. In rbo-runtime/src/machine.rs, reuse decoded matrix words when both source pointers match. Preserve operation order, the x87 environment and the scalar fallbacks.
- Offline library tests passed for runtime (213), recompiler (9) and x87 numeric kernels (17). The reviewed dispatch test also passed and type-checked 12 generated routines against the read-only reference, with 52 reviewed direct edges. No game executable was built or run. The APS impact in Stage 6 Area 4 is still unmeasured.

## 2026-12-13 â€” Resizable window and aspect ratio preference

- The Win32 host enables resizing and maximizing in Windowed mode and presents using the current client dimensions. The guest retains the logical 640Ã—480 client. Borderless and fullscreen keep their monitor geometry.
- The launcher and both runners save and apply Keep Aspect Ratio, enabled by default. Vulkan and Direct3D 11 fit the selected game aspect to the client or stretch gameplay when disabled. Legacy Direct3D 9 uses a fitted destination in its existing Windowed 4:3 mode.
- The window title shows the selected graphics API. The optional title FPS counter and its launcher preference were removed. In-game and diagnostic counters remain.
- Removed the native-wide Stage 1 Area 3 and Area 6 presentation enlargement. Source camera zooms and the Stage 2 Phreeoni presentation remain.
- Validated the launcher preferences and PowerShell syntax, checked the Win32 host, and exercised the aspect ratio calculations with unit tests. In-game visual acceptance remains pending. No game executable or package was produced.

## 2026-12-13 â€” Maintenance, local build rollback and functional checkpoints

- Audited the local workspace without following reparse points. Rotated five inactive binaries and their symbols through a verified ZIP archive. Preserved the active build and four alternatives, together with the existing evidence and user profiles.
- Added Build History / Rollback to the Builder. Activation checks build integrity and source compatibility, updates the selection atomically and retains the previous selection. Pending personal builds stay out of history until the artifact check passes.
- Added a single Player 1 defaults file for arrow keys and Z/X/C/V, a P1 reset button and clean Portable preferences. Existing settings survive updates and activation. No P2/P3 defaults changed.
- Replaced the active F0â€“F8 score with 14 weighted functional checkpoints in five categories. F0â€“F8 remain archived. The generator produces 20 SVGs and updates the README and STATUS.md. CI checks consistency.
- The synthetic retention and portable packaging tests passed. WinForms interaction, physical keyboard gameplay, live branch recovery on testers and public release packaging remain unverified.

## 2026-12-13: Persist Best Times across sessions

- The original startup caller at `00439D76` uses reader `004305F0`. The
  original writer at `004306A0` writes a DWORD version of 1 followed by the
  3,480-byte table at `00483134`. Decode the writer and call it after the
  accepted-record store at `00430814`, preserving registers, flags, and the
  original continuation. The original comparison still selects the records.
- Restrict guest file services to the exact Best Times filename and format.
  Commit the completed file by synchronized temporary write and replacement.
  Report load and save results under `RBO_BEST_TIMES`.
- Development uses a persistent local profile with isolated session copies.
  Portable writes to `UserData/Configuration/AreaRecordTime.sav`, outside
  the package and update targets.
- Checked translation against the base executable read-only and tested two
  writes, a rejected partial write, and a fresh read through the local adapter.
  Live gameplay and a real Portable update still need user validation.

## 2026-12-13: Start the Portable launcher redesign

- Added a Portable home screen in rbo_launcher.ps1 with Play, Check for Updates,
  Settings, logs, and the active build version. Existing settings open in a
  separate dialog. Play and updates reuse the current runner and updater.
- The optional game image comes from the user's original manual. Its local copy
  lives in UserData and is excluded from the package and signed updates.
- Validated package creation and refresh with synthetic inputs, including the
  nonvisual initialization of the home screen and retention of personal artwork.
  Visual acceptance, public installation and build paths, automatic update
  checks, progress and estimates, and the remaining audio and input controls
  are pending.

## 2026-12-13: Connect local recompilation to the launcher

- Added the recompilation dialog to the launcher home. It selects a base-game
  executable and an existing destination under the project's out directory.
  The worker creates a fresh build subdirectory, verifies the executable, and
  only then selects it. The selection remembers the original executable for
  the development runner.
- Progress is reported at generation, dependency preparation, native
  compilation, artifact verification, and activation. The timer estimates
  remaining time from elapsed time and completed milestones. It reports when
  an estimate expires instead of advancing progress prematurely.
- A Portable can open the same dialog from a trusted local development
  workspace. The Portable update channel carries no compiler sources.
- Checked script parsing, destination preflight and original-directory
  rejection. No recompilation, live gameplay, or publication was performed.

## 2026-12-13: Recompile from a Portable to an external directory

- Portable builds now include the recompile dialog and an independent worker
  that uses a source kit, Rust through rustup, and MSVC Build Tools. The launcher
  can find an extracted kit in Compiler or let the user select one. Generate the
  source-only kit locally with create_compiler_kit.py and a product version.
- The worker validates the selected original executable, stages the result in
  the selected destination, verifies the locally generated artifact, and
  installs it as a separate Portable. It does not include the test update
  credentials or enroll the new base binary in the tester channel.
- The source kit is opt-in. Standard tester packages still carry no compiler
  sources. Initial dependencies may require a network connection.
- Tested Portable packaging and external-destination preflight, verified
  that the original directory is rejected, and checked the source kit's
  contents. A full Cargo recompilation and live gameplay remain unverified.

## 2026-12-13: Install the recompilation scripts in the local Portable

- Marked recompilation as advanced and added a tool check for Rust and the
  Visual Studio C++ compiler. The home screen explains that the Play action
  needs no compilation tools.
- Installed three launcher scripts in the local Portable and updated their
  manifest entries. Saved the prior launcher and manifest under
  out/updater-patches and kept the compiler kit separate.
- Verified the installed script hashes and the unchanged runtime hash. The
  installed launcher initialized without opening a window, and its preflight
  accepted an external destination with the original game and the separate kit.
  Full recompilation and visual verification remain pending.

## 2026-12-13: Prepare the local v0.2.352 recompilation test release

- Added a recompilation-only launcher mode and prepared the ignored local
  Release/RBO-Native-v0.2.352 directory. It includes the existing launcher,
  scripts, original-resource checksums, local defaults, and the prepared
  opening. It carries no compiled game runtime, original DATA tree, user saves,
  tester credentials, or compiler kit.
- Verified the release files and source resource hashes, initialized the
  launcher without displaying it, and ran its external-destination preflight.
  Cargo and Visual Studio C++ Build Tools were detected. No game build was
  compiled or published.

## 2026-12-13: Withdraw the asset-bearing local test release

- Removed the prepared opening from Release. The single-executable installer
  must never carry original or converted game assets and must not prompt for
  a separate compiler kit.
- Added an installer worker path that verifies the user's original MPEG and
  prepares the local AVI in the selected destination using the installer's
  converter. The worker can resolve an internal compiler payload. Packaging
  that payload, the toolchain, and the converter into a single executable
  remains pending. No installer or game build was generated.

## 2026-12-13: Build the local single-executable installer

- Added a self-extracting Windows installer with the v0.2.352 compiler source
  payload, Rust/Cargo 1.100.0 for Windows GNU with its bundled linker,
  vendored Cargo dependencies, and the locally available FFmpeg converter.
  Cargo runs offline from the bundled dependency tree. The setup UI prompts
  for the original game folder and destination folder.
- The installer verifies the original game identity and creates the opening
  locally from that copy. The EXE contains no original game executable,
  GameData, prepared opening, or tester update credentials.
- The local installer was assembled at Release/RBO-Native-Setup-v0.2.352.exe.
  Its native nonvisual preflight exited successfully using the original
  executable and an external destination. Audited the payload and checked
  the Windows GNU project build dependencies. Full game recompilation and
  gameplay are pending user validation. No GitHub publication was performed.

## 2026-12-14: Fix DLL linking in the standalone installer

- The first installation translated the original executable successfully.
  Native compilation stopped when Rust could not find dlltool.exe for raw
  Windows DLL imports.
- The revised installer bundles the matching w64devkit dlltool and assembler,
  puts them first on the installer worker's PATH and exercises a real raw DLL
  import during validation. The Rust toolchain still supplies the linker.
- The raw-import sample linked and ran, a fresh Windows GNU Cargo check passed
  for the recompilation and host crates, and the r3 installer passed its native
  preflight with the original game and an external destination. Its payload
  audit found no game assets or tester credentials. Full game recompilation
  remains to be tested. Nothing was published to GitHub.

## 2026-12-14: Configure local Players 2 and 3 in the launcher

- Added a player selector and kept the existing five-second keyboard
  capture. P1 keeps existing defaults. P2/P3 bindings are optional and
  saved independently. Both the development and Portable runners write
  the corresponding records in the original 328-byte control layout.
- Applied the reference mockup's light palette and added an optional
  local artwork grid. Mockup and artwork are excluded from packaged game
  assets. The rest of the dashboard redesign and in-game multiplayer
  validation remain pending.
- Verified distinct P2/P3 scan codes in the development encoder and
  the synthetic Portable test. No game build or publication was made.

## 2026-12-14: Add the launcher's changelog, folders and build status

- Added the news panel, original and destination folder pickers, and bottom
  progress bar to the reference-inspired dashboard. Folder choices persist
  separately and prefill the recompilation dialog.
- The dashboard reflects the worker milestones and estimated time already
  shown in the compilation dialog. It shows 100 percent after verification.
- Development reads this changelog directly. Portable packages and the
  installer include a changelog snapshot. The signed core-only update path
  does not refresh the snapshot.
- The nonvisual layout and progress checks and synthetic packaging tests
  passed. Visual acceptance, the live build flow, and the previously reported
  30 percent stall remain pending. No game build or publication was performed.

## 2026-12-14: Match the launcher artwork and progress colors to the mockup

- Replaced the native green progress display with a blue fill that uses the
  existing build percentages. The local gallery now has a large primary
  cover, a logo header when available, and smaller covers to the right.
- Rendered a preview from the launcher with sample build progress. No game
  build or publication was performed.

## 2026-12-14: Separate build, update and rollback actions in the launcher

- Moved Recompile to the right column and added separate update and build
  history buttons. Development history opens the existing verified rollback
  flow directly. The regular Portable keeps its existing updater and does not
  expose development rollback. The Builder remains separately accessible.
- Captured the updated launcher with sample progress. Parsed the PowerShell and
  checked the development layout and synthetic Portable packaging. No build
  or publication was made.

## 2026-12-14: Detect updates at startup and refine the launcher

- Added a background check for newer signed game versions on the Portable
  GitHub testing channel. The check reads metadata without downloading or
  applying the patch. The primary button switches from Play to Update and
  opens the existing confirmation flow. Manual checks remain available.
- Switched launcher labels to English and rounded the artwork panels and
  action buttons. Captured the development preview using sample update
  and progress data.
- Nonvisual launcher and synthetic package tests exercise the button states.
  A live update from GitHub was not tested. No build or publication was made.

## 2026-12-14: Style Settings and round the build progress bar

- Give Settings the launcher palette, rounded cards for display, audio and
  preferences, and player controls. Preserve the existing preference fields
  and input behavior.
- Round both the track and fill of the blue build progress bar, including the
  empty and completed states.
- Captured both windows offscreen for review. No game build or publication
  was performed.

## 2026-12-14: Add three audio sliders and compact player controls

- Settings shows integer Master, SFX, and Music sliders from 1 to 100.
  Both launch paths pass separate gains to the Windows audio host.
  Master combines with the channel gain. Music also controls the opening
  audio. Existing profiles default the new channels to 100.
- Replaced the player selector with three buttons and arranged the binding
  controls in two columns. Added light-blue dividers and corner accents.
- Captured Settings with sample values. Portable fixtures check the audio
  settings written for launch. Audio playback and local multiplayer still
  need gameplay validation. No game build or publication was performed.

## 2026-12-14: Apply the mockup title bar and light-blue panel outlines

- Added the blue title bar to the main launcher, with drag, minimize,
  maximize or restore, and close controls. Settings retains its own window.
- Applied the mockup's pale-blue outline and corner accents to the artwork,
  actions, changelog, folders, and build progress.
- Captured the launcher offscreen with example progress. No game build or
  publication was made.

## 2026-12-14: Fix the launcher folder picker on first use

- Skip path validation when the picker has an empty starting field and allow
  Windows to choose the initial location. Validate that the original folder
  contains rbo.exe and display selection errors in the launcher.
- Verified nonvisual layout with empty, whitespace-only, missing, and existing
  starting paths. No build or publication was performed.

## 2026-12-14: Select the source executable in Game folders

- The original game picker opens an rbo.exe file dialog. Saved directory
  preferences from earlier versions resolve to the executable when present.
- Game folders owns the Build action, and the redundant desktop source picker
  and sidebar Recompile action were removed. The build workflow receives
  the selected executable and destination. It starts immediately when all
  required inputs are available.
- Validated launcher layout and synthetic Portable packaging. No game build
  or publication was performed.

## 2026-12-14: Turn the manual update check into an Update action

- A manual check on the Portable GitHub channel verifies signed metadata in
  the background. When a newer version is confirmed, Check for Updates
  changes to Update. Installing still uses the existing confirmation dialog.
- The automatic startup check continues to switch the primary Play button.
  No update or an installed version restores the usual button labels.
- Exercised the button transitions without contacting the release channel.
  No build or publication was made.

## 2026-12-14 â€” Restore Portable artwork and expose Build

- scripts/build_portable.py seeds nine local illustrations into UserData/Gallery during creation and updates, preserving existing artwork and excluding the mockup.
- scripts/rbo_launcher.ps1 reserves space for Build and checks for overlap during layout validation.
- Verified nine local Portable copies and checked the layout without launching the game. Existing packaged scripts require a Portable refresh.

## 2026-12-14 â€” Shared setup dashboard, gamepad bindings and update progress

- installer_bootstrap.ps1 launches the Portable dashboard for offline setup. build_standalone_installer.py checks the embedded GNU toolchain, assembler and import library tools. Local setup carries settings and the user-selected cover forward through portable_recompile.ps1. No game data, prepared opening or tester credentials are added to the installer.
- rbo_launcher.ps1 and dinput_session.rs map Windows joystick and XInput buttons, axes and hats into 24 per-player input slots. Device slots depend on Windows enumeration. Physical controller models and reconnect behavior still require user testing.
- tester_dialog.ps1, tester_update.ps1 and github_testing.ps1 report signed update milestones through the build progress bar. ETA is stage-based. recompile_dialog.ps1 tracks Cargo component starts. The public distribution channel is not configured for locally compiled copies.
- Updated test_testing_feed.ps1 and test_github_channel.ps1 for explicit consent and ascending versions. Local signed HTTP and Git fixtures, offline host cargo check and noninteractive launcher layouts passed. No new game build, installer or remote publication. Final offline installation and controller acceptance remain pending.

## 2026-12-14 â€” Create Release Build in the developer Builder

- rbo_builder.ps1 and builder_job.ps1 add a local release action, version selection, collision-safe filenames and an Open Release shortcut. The operation exits before Portable synchronization.
- build_standalone_installer.py prepares a fresh temporary source kit from tracked working files and uses the existing local Portable launcher stub, manifest, vendor tree and offline tools. No original game path is required from the developer.
- Builder validation, PowerShell parsing and a mocked packaging dry run passed. Actual installer creation and offline testing remain with the developer. Nothing was published.

## 2026-12-14 â€” Resolve Git for local release preparation

- scripts/create_compiler_kit.py prefers the developer tools MinGit executable and falls back to Git on PATH. The failed 0.2.521 job could not start git ls-files.
- With Git absent from PATH, created and verified a temporary 141-entry source archive for 0.2.521. The temporary archive was removed. Installer assembly and publication were not run.

## 2026-12-14 â€” Retry transient Testing channel publication failures

- The Portable 0.2.522 package completed locally and verified 476 files. One signed branch was pushed before GitHub returned HTTP 503 on the next push.
- publish_testing_channel.ps1 retries transient network failures up to four attempts with 5, 10 and 15 second delays. It preserves Git diagnostics and rejects permanent errors immediately. Existing per-base publication receipts allow subsequent Builder runs to resume.
- Mocked tests confirmed recovery after two HTTP 503 failures, immediate rejection of HTTP 403, and bounded retry exhaustion. Actual remote synchronization remains pending.

## 2026-12-14 â€” Restore gallery and changelog on existing tester Portables

- Existing signed launcher updates carried only the launcher script. Testers with older packages therefore had neither the nine local artwork files nor the changelog.
- build_portable.py embeds resized JPEG copies and the changelog in the signed tester launcher. On startup it restores missing illustrations in UserData/Gallery and writes the current launcher changelog in UserData. Existing original PNGs are preserved. create_updater_patch.py uses the same media-enabled launcher. The standalone installer continues using the media-free variant.
- Verified that the generated script fits under the existing 1 MiB download ceiling and that a temporary tester profile with no gallery or notes restored all nine JPEGs and the exact changelog through ValidateLayout. No game build or remote publication was performed. Testers on 0.2.522 need a newer version because their installed update checker only advertises newer game versions.

## 2026-12-14 â€” Inline standalone release compilation

- The release dashboard now invokes the existing recompilation worker and timer without showing the secondary Recompile form. The main progress bar receives the phase, percentage and ETA. The dashboard is disabled during compilation and restored afterward.
- On success Build becomes Open folder and opens the verified installation. Errors remain visible in the dashboard and job logs. Retained the worker process handle to reliably read its exit code.
- PowerShell syntax and development layout validation passed. A synthetic worker completed through the inline entry point, reached 100% and restored the main form. Actual release packaging and visual acceptance remain pending.

## 2026-12-14 â€” Release defaults, privacy, controller timing and artwork

- Fresh standalone installations default to 1024x768 windowed Vulkan, native widescreen off, aspect ratio preserved, master 40/SFX 100/music 100, focus-loss pause off, and diagnostic logs on. Existing settings are preserved.
- Release diagnostics omit OS version, CPU/GPU models, GPU driver version, installed memory capacity, and explicit data/config paths. Known local roots are redacted from runtime logs; hardware collection is bypassed for locally recompiled releases. Development and private tester hardware diagnostics remain available.
- Controller timing is logged on newly observed mapped presses when diagnostics are enabled. The metrics record controller API read time, observed-state to guest-reply preparation time and the previous poll interval. Physical switch-to-screen latency is unavailable from these polling APIs. Keyboard input is excluded.
- The standalone release uses the same supplied launcher artwork as private Portables and labels the panel Artwork. Both setup and installed-release modes show Check for Updates, which reports public release availability until the public channel is implemented.
- Offline host cargo check, private context and path-redaction checks, synthetic Portable packaging, release-default validation and both release layouts passed. Real controller latency and final release acceptance remain pending. Original Japanese assets and public update/changelog integration are future work.

## 2026-12-14 â€” Original resource layer and standalone installation location

- Read-only audit of the current installation identified 45 loose CG/Chara/Script files and the English notice. All nine image overrides, the base character/skill scripts and the five font resources have matching names in the registered base PAC archives. Ten loose expansion-only script/object files have no base match. The English patch readme and unpatch instructions establish the overlay origin, but no independently pristine Japanese installation is available.
- NativeHost defaults to original archive resources for the patch namespaces and notice. resource-language.txt in the local configuration accepts original or loose-overrides for future mod work; explicit base-stage safety selections remain active. New Portable and standalone inventories exclude the identified English overlay. Existing files and the source installation are preserved. Opening continues to be prepared from the selected copy's opening.mpg.
- Standalone setup installs directly into the selected empty folder and stages compilation in an adjacent temporary directory. It rejects nonempty destinations and restores an empty destination if final installation fails. The main launcher uses the Explorer-style Windows common item folder picker for Install location.
- The embedded logo is now RGBA PNG; other artwork remains JPEG. The launcher prefers the PNG when older JPEG copies exist.
- Verified all three resource-layer unit tests, offline host cargo check, the signed launcher size and PNG alpha format, exact destination selection and nonempty-folder rejection using synthetic PrepareOnly inputs, and launcher layout initialization. Full Japanese gameplay and visual acceptance of the new picker/logo require user testing. No release package was generated.

## 2026-12-14 â€” RBO-Rebuilt identity and Online entry

- The maintainer validated the original Japanese Caution, skills and dialogue. The opening looked unchanged.
- Renamed active product branding in launcher, Builder, runtime window title, packaging, installer and current documentation. New launcher and Builder entry points use RBO-Rebuilt.exe and RBO-Rebuilt-Builder.exe. Reused the stable launcher wrappers locally and preserved old filenames. Existing tester packages can recreate the new alias from the verified legacy executable. The physical development workspace, tool paths, Cargo package identifiers, legacy private feed, signing key and profile paths remain stable for compatibility.
- The launcher sets its own Windows application identity and reconstructs the original game icon from authenticated local image segments. Standalone setup uses the selected executable's icon after selection; before that it uses a neutral application icon. The Builder uses the original local executable icon when available.
- Replaced the title test label with Japanese/English Online, retaining the existing navigation and Back to Title page. Networking is planned in ONLINE_ROADMAP.md. No netcode or progress score changes are claimed.
- GitHub plugin verified admin access to the private source repo and did not find an accessible RBO-Rebuilt repo. The user authorized renaming, then requested use of the GitHub plugin. Updated the remote README to RBO-Rebuilt and added the Ko-fi URL. The plugin exposes no repository rename operation, so the remote source repository name remains RBO-Native.
- Passed the two title-hook unit tests, Builder validation, synthetic Portable packaging and local icon reconstruction/layout checks. No game build or release was created. Actual in-game Online label and visible taskbar icon await the maintainer's visual acceptance.

## 2026-12-14 â€” Online core audit ON01â€“ON03

- scripts/audit_online_contracts.py verifies the identified base executable hash and 41 instruction anchors plus six scene dispatch entries. Bounded Unicorn probes verified four join-slot cases and five stage-eligibility predicate cases. Only private synthetic state is used; the original installation is read-only.
- docs/development/ONLINE_CORE_AUDIT.md records the three join flags/count, Button 1 release guard, 120-count timer, activation/selection records and input mapping, stage predicate/special condition, character ownership and persistence constraints, and structural determinism risks. ONLINE_ROADMAP.md links the evidence.
- ON01/ON02 are partially verified. ON03 is structural only; a same-input state-hash comparison and snapshot boundary remain pending. No network code, simulation changes, progress score changes or game build were performed.
- The GitHub plugin confirmed the requested new repository name is still unavailable as a readable repository. Its repository metadata and README tools do not expose renaming. The user asked for the manual GitHub settings procedure instead.

## 2026-12-14 â€” ON03 deterministic RNG and ON04 reference snapshots

- scripts/audit_online_contracts.py now probes both branches of original RNG dispatcher 0045F620 across three streams and 192 calls per run. Identical seeds reproduced all outputs and the RNG page. A perturbed seed diverged, and restoring the page reproduced the entire sequence. The seed initializer 0045F540 uses GetTickCount at 0047A0D4; synthetic equal/different clock replies confirmed clock-dependent seeds.
- Added isolated in-memory snapshot capture and restoration in rollback_snapshot.rs, memory.rs and x87.rs. FixedStep exposes an active-clock guard. The snapshot includes CPU/FPU/memory/quarantine/allocator/counters, rebuilds derived indexes, and rejects live diagnostics, native imports, host service history, active clock, worker mappings and native resource leases. It is not called in normal gameplay.
- Two Rust unit tests passed. Compared equal-input hashes at all four synthetic ticks, divergent input, restoration and reexecution hashes, FPU state, quarantine and allocation reuse, memory budget and active leases. Reference debug fixture mapped 67,200,132 bytes (about 64.1 MiB); capture 10.882 ms, restore 13.154 ms, four synthetic replay ticks 0.408 ms excluding hashing. These are fixture timings, not measured gameplay costs. Full copies exceed a 120 APS tick budget (8.333 ms) and motivate incremental snapshots.
- Six existing Fixed Timestep tests passed. Live-game determinism, deterministic side effect boundaries, snapshot optimization and online integration remain pending. No game build generated.
- ONLINE_ROADMAP.md records the approved online pause behavior: local menu opens while the shared simulation continues, including focus loss. Offline pause behavior remains unchanged. Menu routing and network synchronization still require implementation and verification.

## 2026-12-14 â€” ON04 incremental rollback snapshots

- Track dirty 4 KiB guest pages on all memory write paths and share unchanged page contents and groups across snapshots. Restore reuses matching regions and copies divergent pages only; mapping changes, permissions, allocator metadata and derived cache invalidation remain supported.
- The isolated 64.1 MiB Debug fixture measured a first capture of 26.774 ms. For 1,024 distributed changed pages (4 MiB), capture p95 was 1.472 ms and restore p95 was 0.755 ms, excluding hashing and simulation. The full-copy reference was 10.882 ms capture and 13.154 ms restore. Detailed timings are in ONLINE_CORE_AUDIT.md.
- Runtime library tests passed (219 passed, 14 ignored), including restoration across retained frames, divergent branches, all write paths and mapping changes. Live gameplay boundaries, actual dirty-page rates, bounded history and end-to-end 120 APS verification remain pending. No game build was generated.

## 2026-12-14 â€” ON05 GGRS rollback library integration

- Reviewed MK-3D-rollback, SF4 Ember Netplay, Timestone, GGPO, GekkoNet and GGRS. ONLINE_CORE_AUDIT.md records the library comparison, selection rationale and remaining live contracts.
- Added an optional pinned GGRS 0.11.1 dependency, online-experiment feature and online.rs adapter. Its session configuration uses the existing 120 Hz constant, two or three slots, two ticks of input delay and an eight-tick prediction window. Ordered save/load requests use ON04 shared snapshots; each advance is checked for exactly one logic update. Failed requests invalidate the isolated session. Capture/restore/replay/hash/simulation timing and copied payload metrics are exposed.
- Isolated sync tests verified two and three slots with checksums. Three in-memory P2P peers each advanced 120 logical ticks with four ticks of delayed packet delivery, replayed eight extra updates in total and matched the final reference hash. The isolated run measured p95 0.029 ms and max 0.187 ms per session advance/request batch without full diagnostic hashing. Full runtime library tests passed (222 passed, 14 ignored); offline locked cargo check passed.
- Cargo.lock records 17 added packages, and THIRD_PARTY_NOTICES.md plus third_party/licenses preserve upstream notices. The varinteger archive supplies only an MIT declaration in its README/metadata, so its README is retained. Cargo downloaded the dependencies to its existing registry cache.
- The tests use synthetic logic and an in-memory transport; real peer connections, live game snapshots, efficient checksums, pacing, side-effect isolation and the Online menu are pending. No game build or publication was performed.

## 2026-12-14 â€” ON06 isolated tavern and character selection integration

- Added online_tavern.rs under the optional online-experiment runtime feature and connected its ordered two/three-peer roster to GGRS. A configured local physical controller feeds only its agreed guest slot. Original fourteen-button masks replace finalized physical poll samples; previous history and the original edge routine are preserved. Missing participants receive the original Button 1 pulse; the release guard and countdown remain intact.
- An immutable participant-owned selection plan maps the original fifteen local browsing indices to unique virtual session indices, verifies the loaded record digest and adapts the original conflict check/store while restoring the browsing cursor. Source resolution distinguishes remote records from local saves. Stage transition validation requires all accepted slots and an empty unused slot; the original stage predicate retains authority.
- Extended scripts/audit_online_contracts.py to verify 50 anchors and execute the original input, join, release, occupied selection initialization, duplicate comparison and index store/lookup paths for two and three participants with synthetic memory and stubbed presentation. All original stage eligibility and RNG probes passed. Five Rust tavern tests passed, including 120 logical GGRS ticks for both participant counts. The ON05 three-peer delayed-input test uses the new roster builder and recovered eight updates. The full runtime suite passed 227 tests (14 ignored), and offline locked cargo check passed.
- Live dispatcher integration and remote character field exchange/validation, per-owner browsing, cancellation and confirmed save service routing remain pending. This prototype does not read or write remote character files, change original logic, or generate a game build.

## 2026-12-14 â€” ON07 paced network/rollback benchmark

- Added online_pacing.rs inside the optional online experiment. It schedules with the existing 120 Hz constant, keeps logical debt and a single input sample on stalled frames, counts replay separately, honors GGRS waits, and polls transport even when blocked. Prediction-horizon stalls suppress redundant advance/save requests until confirmed input advances. The existing offline fixed-step logic is untouched.
- Added negotiated timing configuration to the GGRS and tavern builders. The standard 8/2 profile remains the default; tested alternative profiles are 14/4 and 20/12.
- Added the opt-in online_network_benchmark.rs test. A real monotonic clock paces two and three isolated participants with controlled per-direction latency, jitter, reordering and random packet loss, 480 ticks per participant, 64/256 distributed dirty pages. Eleven post-gate cases completed all ticks and matched an independent state hash. Results, workload, metrics definitions and reproduction command are in ONLINE_CORE_AUDIT.md. Three-peer harsh 14/4 restored 120 APS, reduced p99 gaps from 26.75 to 11.15 ms at about 5% measured loss. The stress 20/12 profile restored 120 mean APS from 106.25 with 20/6, and reduced replayed updates from 2,819 to 396; worst one-second count was 118, and maximum rollback batch 16.959 ms.
- Full runtime suite passed 228 tests (15 ignored including the separately executed benchmark). No real network packets, game execution, new game build, or publication. Real gameplay APS, live service/side-effect boundaries, actual process memory and remote transport are outstanding.

## 2026-12-14 â€” Online title and direct-IP connection test

- Extended the existing title font atlas and reviewed hooks to render Host Game, Join Game and Back to Title. Confirming Host/Join suspends at a synthetic host service and resumes the original title epilogue with balanced stack. The Windows callback driver opens a cancellable owned dialog, with the network worker independent of guest state.
- Added online_connection.rs: host TCP roster/ready/digest exchange, direct GGRS UDP transport with bounded packets and session token filtering, IPv4 LAN/VPN address selection, two/three-player slots and selectable timing presets. Runs the isolated snapshot/pacer bridge for 600 ticks per peer and presents APS, sampled peak RTT, replays, rollback cost and final hash verification. No game assets, character data, or live guest state are sent.
- Enabled the online experiment in the Windows host and added direct references to the already locked bincode/getrandom packages. Fetched missing locked dependencies into the Builder's external Cargo cache; offline dependency tree and host/recompiler checks passed. Standalone packaging now checks the offline vendored package versions against Cargo.lock and refreshes a stale vendor bundle in temporary storage when the developer creates a release. Python syntax/lock mismatch check passed; no release or build was generated.
- Actual localhost TCP/UDP tests passed for two and three participants, 600 ticks and 120 APS per peer with matching final digests. Runtime library suite passed 229 tests (16 ignored including the separately executed network tests). Title navigation, quad cleanup and service suspension/resumption tests passed. Visual acceptance and testing between computers remain pending.
- The live game remains gated: native services, active thread contexts, deterministic clock/RNG and complete live rollback state, character exchange and confirmed persistence require further implementation. No gameplay logic changed, no game executable was built, and no network publication occurred.

## 2026-12-19 â€” Cooperative rollback execution and connection dialog faults

- Reviewed ten developer sessions, including five from 0.2.8. Four showed the same WM_ENTERIDLE message fault during Host/Join. Routed that notification to the native window and separated the Online title service sentinel addresses from the guest thread return address.
- Extended incremental snapshots with owned worker mappings and complete guest worker contexts, pending service requests, virtual events, thread handles, deadlines and the 120 Hz virtual clock. Added rollback_process.rs and connected it to the existing GGRS session and online pacer. The offline dispatcher retains its existing behavior.
- Added optional read-only resource checkpoints to files.rs and files/prefetch.rs, including file cursor and handle restoration. Retain local metadata checks and invalidate prefetch state on restore.
- Targeted worker, wait, resource and GGRS rollback tests passed. Controlled two/three-player paced fixtures completed 120 updates in approximately one second with matching reference states. Incremental capture/restore timings and all ten log summaries are in ONLINE_CORE_AUDIT.md.
- Real remote connectivity was reported by the maintainer. Live game handoff, native graphics/audio and COM state, actual scene tick boundary, remote characters and confirmed persistence remain pending. The connection probe cannot yet start live gameplay. No game build or publication occurred.
- Full runtime library suite with online-experiment passed 235 tests (16 ignored); Windows host test compilation passed and the WM_ENTERIDLE routing regression test passed.

## 2026-12-19 â€” Synchronized game lobby, character files and confirmed media

- Added a separate real-game protocol in online_connection.rs, keeping TCP/UDP open across content and title agreements, selected character exchange, cooperative GGRS synchronization and 120 Hz execution. The diagnostic probe keeps its previous protocol. The lobby issues a one-use title transition authorization consumed by title_settings.rs at the original Start Game branch 0046C0C1.
- Added online_character.rs with the reviewed base-game file decoder and session read-only virtual character files. File integrity matches the original 0044E960, 00460190 and 0045F5D0 paths. A read-only scan of 289 saved file instances matched their integrity words. The audit script verified 57 instruction anchors, six scene dispatch entries and five synthetic source cipher cases. Local selected file access uses the native save resolver. The selection plan supports the virtual browsing indices, with no remote save writing to disk.
- Added online_media.rs and integrated its confirmed-only command journal into cooperative snapshots and the real game pacer. Native command playback is ordered, discards speculative effects and rejects restores across committed effects or failed media submission. The Windows graphics/audio adapters expose existing resource IDs and native dispatch, and the modern renderer accepts copied scene/camera/draw metadata. The original offline path is preserved.
- Real localhost TCP/UDP fixture tests for two and three players exchanged synthetic character files, completed 120 ticks and matched final checkpoints. Media ordering, virtual character file restoration, source format and game lobby tests passed; Windows host test compilation passed.
- Resource allocation/release, native locks, streaming audio/notification state, semantic character validation, actual title-session ownership and input/tick handoff, pause behavior and confirmed persistence still require integration. No playable Start Game action is enabled in the existing diagnostic dialog. No game build, publication or gameplay run was performed.
- Repeated three-player test exposed a late-confirmation race. The pacer now distinguishes network-received input from the confirmed frontier actually reconciled by the guest; media effects use the latter. The retest completed 120 timed ticks at 119.64â€“119.79 APS including confirmation, zero debt, and matching two/three-player state after a final reconciliation tick. Added selected-file and irreversible native media failure regressions; both passed. The initial full runtime suite passed 240 tests (16 ignored) before these follow-up tests and the confirmation fix.

- The native-media registry also checks for resident and retired native worker contexts. Transport errors remain terminal and are checked before committing native effects. Windows host test compilation passed after these guards.
- Full runtime suite after the applied-confirmation fix passed 242 tests (16 ignored). The diagnostic connection probe now also reconciles its final predicted input and reads the corrected frame-600 checkpoint while preserving its existing wire protocol and reported tick count. Final game-lobby retest on two and three localhost peers completed 120 timed ticks at 118.73â€“119.76 APS including confirmation, with zero debt and matching corrected frame-120 checkpoints. The latest Windows host test compilation passed.
- The existing diagnostic probe separately passed on real localhost TCP/UDP for both two and three participants, 600 timed updates each at 120.0 APS, matching corrected checkpoints, and no rollback in that local run.

## 2026-12-19 â€” Mutable media restoration and native worker ownership

- Added online_resources.rs and integrated texture/PCM shadows into cooperative checkpoints. Added logical locks, 4 KiB shared PCM pages, duplicate sample groups, exact rational sample timing, virtual notifications and identity-ordered texture/secondary sound/notification lifetime commands. Native Vulkan and DirectSound confirmed sinks verify resource IDs and apply payloads without exposing native pointers in guest memory. Modified services.rs, memory.rs, rollback_process.rs, online_media.rs, and the Windows graphics/audio adapters.
- Added cooperative park/cancel/commit in the Windows native thread registry. Preserve pending waits and complete guest contexts and transfer the original TEB/stack mappings only after OS entries exit. Added shared-process adoption, thread/event token restoration, clock origins and source Start Game continuation to the cooperative runtime. Native event modes and pending signals are tracked for the transfer. Read-only file forking retains active source handle IDs and cursors. PreparedOnlineHandoff guards cancellation on preflight failure.
- Full runtime tests passed (246 passed, 16 ignored). Eight native Windows worker tests passed, including actual wait/cancel/transfer/restore. Fake native DirectSound wrapped writes passed. The additional shared-media fixture measured p95 capture 0.0219 ms and restore 0.0226 ms for 36 MiB of logical resources across 120 checkpoints. Host test compilation passed. No new game build or gameplay launch, publication or original file changes.
- Real UI Start Game remains gated pending exclusive resident driver handoff, canonical clock/RNG state, deterministic native input/window callbacks and exact scene tick boundary, GPU readback/legacy resource contracts and confirmed save progression. The resource and worker fixtures do not establish actual multiplayer gameplay compatibility or live APS.
- Final resource regressions passed after avoiding redundant PCM comparison copies and hashes for already-shared pages. The repeat 36 MiB fixture measured p95 capture 0.0279 ms and restore 0.0277 ms. The paced cooperative two/three-player regression completed 120 ticks in 1000.769/1000.689 ms, replaying three/five updates with matching state. The runtime also passed an offline-feature cargo check.

## 2026-12-19 â€” Original source input and timer synchronization; separate tester publishing

- Added the prepared source checkpoint 00439E39 for the cooperative owner.
  The guarded AOT poll call consumes one ordered GGRS input frame, keeps
  unused player slots neutral and lets the original edge/history routine
  run. Raw keyboard shortcuts are neutralized while direct keyboard text
  remains outside this controller contract. Source timer gates retire one
  logic update per virtual 120 Hz frame, retaining the source transition
  draw decision. Partial ticks cannot be captured.
- Added source Start and pump entry points in online_connection.rs and
  rollback_process.rs. The Start agreement compares the actual execution
  hash, including original timer/input memory and virtual clock origins.
  Expanded the source audit to 64 instruction anchors and six original
  dispatcher cases, including title to tavern, tavern to Stage Select and
  Stage Select to gameplay. Source logic/update and rendering calls are
  isolated in these cases; live native adoption, canonical starting state,
  direct keyboard/window routing and real scene loading still require
  integration before the Online menu can enable playable Start Game.
- Added **Update Github Repo** in rbo_builder.ps1 and builder_job.ps1.
  The Portable actions now only refresh and archive local packages.
  The explicit publisher validates the selected development executable,
  version and image digest, exports the tester launcher independently and
  signs patches for compatible archived bases. Updated UPDATES.md and
  LAUNCHER.md. The private Testing repository and no-release protocol
  remain in use.
- Builder validation and tester launcher export/parse succeeded. Two signed
  synthetic development updates were published to a local bare Git
  repository, installed by the tester updater and retried without duplicate
  publications; the local Portable hashes and saved data stayed intact.
  The selected real 0.2.8 build inventory matched its recorded executable
  and image hashes. No real GitHub publication, new game build or original
  game execution.
- Runtime library regression suite passed 248 tests with 16 ignored.
  The additional source Start digest test and the final source poll/timer
  regression passed, including rejection of a non-120 Hz source timer.
  All five tavern input/selection tests passed, and the final offline
  runtime, host and recompiler test-target checks passed.

## 2026-12-19 â€” Experimental Start Game connection and live source driver

- Replaced the Host/Join connection-test dialog with a retained GameLobby,
  explicit existing character slot selection, virtual slot display and
  Start Game action. The selected save envelope is exchanged only between
  session participants. The real-game wire protocol is now v2.
- Connected callback_probe.rs to the reversible native handoff, original
  title Start branch, cooperative source checkpoint, GGRS pacer and
  confirmed Vulkan/audio sink. All peers acknowledge the worker transfer
  before ticking. Added the shared clock handshake, native-only message
  pump and launcher-mapped local player input sampler. The original tavern
  transition verifies the agreed occupied character slots. Unsupported
  services or incompatible start state fail explicitly instead of starting
  an unsynchronized game. A rejected start restores the title baseline.
- Reused the original deterministic filename formatting helpers and kept
  local focus/window queue effects outside the shared source simulation.
  Added periodic confirmed GGRS checksums and immutable guest memory group,
  texture and PCM digest caches. The full-memory checksum fixture initially
  ran at 63â€“68 APS; the repeat source fixture reached 119.68â€“119.77 APS with
  zero pending ticks and matching digests across two and three participants.
  Memory cache invalidation/restoration and the four media tests passed.
- The connected pilot still requires a real game execution with matching
  live title states, canonical timer/RNG state, source resource identity,
  original scene-loading services and selected character behavior. The
  fixed source checkpoint and checksum tests use simulated dispatch bodies;
  no actual multiplayer gameplay, direct legacy joystick binding, local
  pause overlay or save confirmation is declared validated. No new game
  build, original game launch or remote publication.

- Final loopback regression passed all three game-lobby tests. The source
  dispatcher fixture completed 120 ticks at 119.78â€“119.79 APS with zero
  pending ticks and matching final states for two and three participants.
  The negative test introduced a different resident word, rejected Start
  on both peers and restored each original checkpoint. The Windows native
  waiting-worker handoff/restore test and final offline cargo checks passed.

## 2026-12-19 â€” Host-only Start Game and Vulkan handoff registry

- Reviewed the latest PC 0.2.82 session
  `menu-v0.2.82-20261219-190343-2ab3bb5b` in the local logs archive.
  Line 43 of native-errors.log reports the resource registry mismatch;
  completion records native exit code 0. The source gameplay driver did
  not begin, so its APS are not measurable from this session.
- Vulkan textures are stored separately from the legacy Draw texture map.
  Exported their live COM surface identities from the same Vulkan State
  that exports CPU texture shadows, and retained strict duplicate and
  mismatch validation. Failures now identify the object and expected kind.
- Real-game protocol v3 requires a single host-only Start command over
  the established TCP connection before clock agreement or source Start.
  The joining dialog waits cancellably for that command and advances
  automatically; it never offers a Start Game button. A host disconnect
  releases waiting guests with an error and their title state is retained.
  Both roles must use the same updated executable.
- Added regression coverage for Vulkan shadow/identity registration and
  the host-only start and disconnect barrier. No game build, game launch,
  logic-rate change or remote publication.
- All four game-lobby tests passed, including the two/three-player
  transport, exclusive host start, disconnect, and checkpoint rejection
  cases. The Vulkan texture registry handoff test and offline checks for
  runtime, Windows host and recompiler passed. Real gameplay remains to be
  validated using the updated executable.

## 2026-12-19 â€” Solo online rollback pilot

- Host Game accepts a one-player test lobby, without a configured external
  IP address or listening port. The local GGRS session still uses the
  original Start Game handoff, snapshots, virtual character namespace,
  120 Hz source pacer and confirmed media. Unused guest slots stay neutral.
- Extended the runtime, roster and character registry limits to one
  through three participants. Remote joining and the network diagnostic
  continue to require two or three participants.
- Added a solo source-lobby regression and expanded the original input
  and join-slot fixtures. No new game build or gameplay launch.
- Offline runtime, Windows host and recompiler checks passed. All five
  game-lobby tests and five tavern tests passed. The solo source-dispatch
  fixture completed 120 ticks at 119.74 APS with zero pending updates;
  the two/three-player regressions also passed. Actual gameplay remains
  unverified.

## 2026-12-19 â€” Rollback presentation coordinate services

- Reviewed the solo 0.2.83 session
  `menu-v0.2.83-20261219-192348-df47f8c2`. Line 45 of native-errors.log
  reports unsupported service 200005E0; the selected image import manifest
  identifies USER32.ClientToScreen. The session closed normally (exit 0).
- Reviewed original presentation routine 00413A90, specifically the zero
  point passed at 00413E4C and subsequent GetClientRect/SetRect calls.
  For the verified return site 00413E52, the cooperative owner uses a
  deterministic logical client origin. GetClientRect returns the existing
  640x480 source canvas and SetRect copies the original coordinates.
  Vulkan uses its own native presentation window and ignores the desktop
  destination offset. Offline window-coordinate handling is untouched.
- Unsupported online imports now log the import name when available,
  the guest service address and the return address.
- Source audit passed 70 anchors and six dispatcher cases. The new
  geometry-service regression ran the import sequence through cooperative
  execution, restored the snapshot and produced the same final state.
  Offline runtime/host/recompiler checks passed. No game build or launch.
  The full real solo gameplay route remains unverified.

## 2026-12-19 â€” Synchronized calendar services

- Reviewed the latest solo 0.2.831 session
  `menu-v0.2.831-20261219-193326-85147dc0`. It reached the source
  checkpoint and recorded `RBO_ONLINE started players=1 simulation_hz=120`.
  The next error was unsupported GetLocalTime (20000470, return 004344B5).
  The session subsequently exited normally with code 0.
- Original 00434480 samples SYSTEMTIME into 00AF0358 and copies it into
  00AF0348 after the reviewed calendar-dependent processing. The runtime
  now handles GetLocalTime and GetSystemTime from the host's agreed local
  and UTC calendar origins. Calendar progression follows the virtual
  120 Hz simulation, including midnight, month/year changes and leap days.
  Snapshots retain the origins and virtual frame and include them in the
  execution hash, so rollback replays exactly the same calendar reply.
- The real game wire protocol is v4 and sends both calendar origins with
  the agreed timer origin. The original native calendar services continue
  to operate as before in offline mode. Added calendar rollover, restore
  and multi-peer clock-agreement coverage. No new game build or launch.
- Checked 74 source anchors and six dispatcher cases. The virtual
  calendar leap-day/midnight/restore regression and all five game-lobby
  tests passed, including host calendar agreement and solo execution.
  Offline runtime, host and recompiler checks passed. Actual gameplay
  after the calendar service still requires the next user trial.

## 2026-12-19 â€” Deterministic resource path extension replacement

- Reviewed the latest 0.2.833 solo log
  `menu-v0.2.833-20261219-195100-3cb8926f`. It reached the source
  checkpoint and started the cooperative session. The failure at line 56
  was PathRenameExtensionA (20000040, return 0046C830). Completion
  recorded native exit code 0.
- The original 0046C820 wrapper delegates string extension replacement
  through SHLWAPI at 0046C82A. Added the deterministic ASCII MAX_PATH
  subset to the rollback service, preserving the native dot, backslash,
  space and forward-slash behavior, success/failure returns and bounded
  NUL-terminated writes. This edits only guest path strings. Non-ASCII
  code-page-sensitive paths still require a reviewed deterministic
  contract; the offline native ANSI implementation is unchanged.
- Added the source import regression that restores and replays the path
  operation, and a Windows native-equivalence test covering the path
  cases and buffer boundaries. No game build or gameplay launch.

## 2026-12-19 â€” Rollback-owned graphics device capabilities

- Reviewed the 0.2.834 solo session
  menu-v0.2.834-20261219-200256-ddf060a4. It started the 120 Hz
  cooperative session and passed the path extension operation before
  rejecting IDirect3DDevice7::GetCaps (21008030, return 0040E2C1).
- Captured the modern adapter's existing 236-byte descriptor at the
  native checkpoint in ddraw_session.rs. online_resources.rs stores it
  by guest device identity, validates its binding, hashes the descriptor
  and responds with a bounded guest write during rollback. No graphics
  driver query is required during replay. Different capability
  descriptors across peers remain guarded by checkpoint agreement.
- rollback_process.rs regression passed through the actual service
  decoder, with byte-exact output, an untouched sentinel and matching
  restored/replayed state hashes. Runtime/host/recompiler cargo check
  passed. The read-only source audit passed 79 anchors and six
  dispatcher cases. No new game build, launch, or publication.
  Live gameplay and mixed-hardware session validation remain pending.

## 2026-12-19 â€” Confirmed stencil clear HRESULT and diagnostics

- Reviewed 0.2.835 solo session menu-v0.2.835-20261219-201543-a56bd935.
  The session started at 120 Hz, progressed beyond GetCaps and reached
  atlas image conversions before the generic confirmed-media failure.
  The log omitted the command and native result, so the exact failing
  command cannot be established from that recording.
- Identified a definite mismatch in online_media.rs: the source
  0040F1B0 stencil-only clear (flags 4, stencil FF) returns
  D3DERR_INVALIDCALL (8876086C) on the modern D16 renderer, while the
  journal predicted and required zero. The journal now returns that
  exact HRESULT to guest execution and verifies it at confirmation.
  All other commands still require zero and no guest writes or error
  side effects. Unexpected results and native invocation errors now
  identify frame, command index, bounded command description and
  applicable expected/actual return values.
- Added a source import/replay regression in rollback_process.rs and
  exact-success/mismatch and terminal confirmation coverage in
  online_media.rs. The targeted tests passed, and the original source
  audit verified 83 anchors and six transition cases. No game build
  or launch. The next live trial must confirm scene progression.
  Full cooperative rollback test group passed (12/12); media journal tests passed (2/2).

## 2026-12-19 â€” Reversible online save file services

- The 0.2.836 solo log menu-v0.2.836-20261219-202711-a1bea20d
  progressed beyond the confirmed-media error. The last online sample
  recorded 3001 confirmed ticks, zero pending, 648 recovered and
  119.97 APS. It then stopped at CreateFileA (20000330, return
  0042350D). The source 004234F0 wrapper uses GENERIC_WRITE,
  CREATE_ALWAYS and sharing 2. The old diagnostic omitted the pathname.
- Extended online_character.rs from immutable character reads to
  rollback-owned session saves. The exact character, replay, gallery,
  area-record and key-configuration write families now support bounded
  open, write, seek, size, close and subsequent read. Character attribute
  and deletion operations affect the virtual session slots. File contents,
  open handles and positions are snapshotted, with shared copy-on-write
  bytes and cached content digests. The write ABI uses the existing
  bounded replay handle range, with the individual save limits enforced
  by the session owner. The source and local profiles are never modified.
- Added canonical save-open diagnostics and tests for all five file
  families, partial writes across restore, rereading saved bytes and
  rejecting invalid names. The actual CreateFileA / WriteFile /
  CloseHandle / ReadFile regression through rollback_process.rs passed
  with matching replay hashes. Original-source audit passed 87 anchors
  and six dispatcher cases. Existing read/integrity tests passed.
- Session data is temporary. Confirmed owner-specific durable rewards
  and ranking read/write agreement remain future work. No new game
  build, launch or publication; next solo trial is required.
  Runtime, Win32 host and recompiler checks passed; all five game-lobby tests passed, including solo and two/three-peer synthetic transport.

## 2026-12-19 â€” Confirmed offscreen surface lifetime

- Reviewed 0.2.84 solo log menu-v0.2.84-20261219-204122-f6c8e61c.
  The previous CreateFileA blocker was passed: the log records
  chr_data01.sav opened in session storage. The last online sample
  recorded 3001 confirmed ticks, 119.98 APS, zero pending and
  721 recovered. The next failure was IDirectDraw7::CreateSurface
  (21000060, return 004134C0).
- Audited the source offscreen wrapper 00413420. It generates a
  zero-initialized 124-byte descriptor with flags 7, eight-pixel
  aligned dimensions and offscreen caps, optionally requesting video
  memory, system memory or rendering support. Its callers include
  replay preview (004349BC), gallery (00434C02) and renderable
  offscreen allocation (0046B04E). The old log did not identify
  the exact caller or caps.
- Added explicit offscreen create/release commands and rollback-owned
  descriptors in runtime services, com32, online_resources and
  online_media. The native confirmed handler reuses the DirectDraw
  creation bridge, checks COM allocation order, and resolves the
  source video-to-system-memory fallback within the confirmed command.
  Vulkan and D3D11 release the GPU target mapping before recycling its
  identity; queued copy commands retain their own references. Confirmed
  black fills update the modern offscreen target without switching
  the current target. Offline dispatch is unchanged.
- Tested original import ABI create/copy/release/recreate with equal
  rollback state hashes and ordered confirmation. Descriptor validation,
  four existing media-resource regressions and a headless Vulkan
  copy/release/recreate test also passed (seven tests total).
  Runtime, host and recompiler checks passed. Source audit verified
  95 anchors and six dispatcher cases. Actual confirmed native COM
  creation during gameplay and GPU readback into speculative guest
  memory remain unvalidated. No game build, launch or publication.

## 2026-12-19 â€” Online timing diagnostics and independent presentation

- The previous 0.2.84 solo log reported 556 recovered ticks out of 592
  at its first sample and 721 recovered by tick 3001. A cumulative
  119.98 APS average cannot distinguish short stalls and catch-up
  bursts. The synchronized source driver also forces one draw gate
  per logic tick, which tied successful game presentations to the
  120 Hz source rate.
- Added one-second online timing records and a final summary in
  online_diagnostics.rs and callback_probe.rs. These include wall
  and simulated time, original guest logic counter and paused QPC
  sample/rate, interval speed ratio, update and presentation 1%
  lows, longest gaps, short/late tick counts, wall debt and
  recovery, input prediction, reexecution, snapshot capture/restore/
  hashing time, copied bytes, and native confirmation cost. GGRS
  statistics report RTT, sampled RTT-delta jitter, send queue,
  bandwidth, peer frame offsets and interruption/resumption by
  slot without IP addresses. Solo RTT is unavailable, never zero.
- Vulkan and Direct3D11 now cache complete confirmed source frames
  on the GPU and present the latest cached image separately from the
  fixed 120 APS scheduler. A repeated presentation never executes
  guest code or flushes partial source work. Extra presentations
  yield to the next simulation deadline using the last measured
  presentation cost. The host logs captured, uniquely displayed and
  repeated frames independently. Legacy D3D9 retains source-driven
  presentation and separate measured present counts. Genuine
  additional source-rendered frames or interpolation are still
  outside the evaluated implementation.
- The Python performance summary now preserves structured online
  pacing, clock, rollback, network and presentation records and
  per-peer RTT aggregates, including the previous compact log format.
  Existing offline summary fields and the game simulation rate remain
  unchanged. No game build, installation, launch or publication.
- Validation: both headless cached-image tests passed on Vulkan and D3D11, both pacing tests passed, the host diagnostic-counter regression passed, five lobby/transport tests passed, ten Python summary tests passed, and runtime/host/recompiler cargo check passed. Live presentation throughput and speed stability remain pending.
- Follow-up logs from version 0.2.841 arrived while this work was in
  progress. Its solo run reached all four offscreen surface creations,
  then fell to 103.11 cumulative APS with 840 pending and 2609 recovered
  at tick 5172. It later ended at the unimplemented DestroyWindow
  service. A separate multiplayer attempt rejected different starting
  checkpoint hashes before gameplay. Added host-side mismatch diagnostics
  identifying the rejecting peer slot and local/remote hash prefixes,
  also preserved in the JSON summary. The mismatch and DestroyWindow
  contracts remain separate work. No claim of actual post-change speed
  or FPS is made.

## 2026-12-20 â€” Online gameplay pacing, terminal exit and checkpoint comparison

- Reviewed 0.2.842 solo session menu-v0.2.842-20261220-005534-bb36bb03:
  5018 confirmed ticks, 109.70 APS, 45.58 APS 1% low, 469 last-accounted
  pending and 2181 recovered ticks. Presentation averaged 1572.06 FPS
  including 68535 repeats; its 1% low was 67.87 FPS. In 14 complete
  Stage 1 Area 1 windows, weighted APS was 103.86 (91.68â€“125.34), actual
  presentation averaged 25.96 FPS, and simulation consumed approximately
  8.5 ms per tick in the slower windows before media confirmation.
  There were zero predicted/replayed updates and zero rollback loads.
  The solo run ended at DestroyWindow, return 00439E86.
- The latest multiplayer session menu-v0.2.842-20261220-030124-5547b1a8
  rejected different initial hashes before simulation. No FPS or APS
  were measured. The matching 0.2.841 host/Mambo log pair also showed
  matching virtual kernel digests but different guest, memory and media
  digests. The source-specific peer digest now omits only local
  diagnostic instruction/update counters and historical allocation
  bookkeeping; actual CPU state, memory bytes, allocator topology and
  native resource state remain checked. Local rollback snapshots retain
  all diagnostic counters. Updated the game control protocol and
  exchanged eight component hashes plus up to 128 region digests.
  Host logs identify mismatched components and guest region bases
  without exchanging original assets, guest memory or profile data.
  This locates genuine differences; live cross-machine checkpoint
  equivalence remains unverified and the mismatch is still a blocker.
- Restored the original 60 Hz gameplay source draw cadence using
  agreed tick parity; the input/logic gates remain exactly 120 Hz.
  Modern swapchain presentation remains uncapped and independent.
  The maximum catch-up batch is two ticks, letting the host present
  between source draw intervals while retaining all debt.
- Converted source main-loop DestroyWindow at 00439E84/00439E86 into
  a reversible terminal frame. The actual host closes only once the
  terminal frame is confirmed; speculative termination can be
  rolled back. Native-owned cleanup remains on the host. Later
  original shutdown persistence is still outside the session save
  contract; no durable progression is promised.
- Runtime/host/recompiler checks passed, 98 source anchors and six
  dispatcher cases passed; confirmed-exit restore, source hash and
  timer gate regressions passed, five lobby tests passed (including
  actual loopback transfer and component/region mismatch rejection),
  four media-resource and two pacing tests passed, and ten Python
  log summary tests passed. No game build or launch. The next trial
  must validate actual APS/FPS and checkpoint agreement between PCs.

## Online â€” Open lobbies, DNS and presentation diagnostics

- The Windows Host/Join dialog now separates the address and TCP/UDP port
  (default 27888). Hosts bind to all IPv4 interfaces by default; guests can
  enter an IPv4 address or DNS name resolving to IPv4.
- The host opens a one-to-three-player lobby, updates its count on join or
  disconnect, and freezes the roster on Start Game. Solo testing uses the
  same entry point. Only the host can authorize the synchronized start.
- Game protocol 000006 registers observed UDP endpoints over the host route.
  Guest-to-guest traffic is forwarded by the host, so guests need no inbound
  port forwarding. A publicly reachable host must allow TCP and UDP on its
  chosen port. IPv6 and automatic NAT traversal are not implemented.
- Vulkan prefers Immediate, then Mailbox, then FIFO if required by the
  surface. Logs record the selected mode and online repeat deferrals to
  diagnose presentation limits while retaining the 120 Hz simulation and
  original deterministic draw cadence.
- Changed online_connection.rs, online_dialog.rs, callback_probe.rs,
  online_diagnostics.rs and renderer.rs. Runtime, host and recompiler
  cargo checks passed; six game lobby unit tests passed, including dynamic
  one/two/three-player rosters, DNS localhost and real loopback traffic.
  Public Internet connectivity, gameplay APS/FPS and cross-PC checkpoint
  agreement remain to be validated. No game build or launch was performed.
- Future UI work: move the connection and lobby controls into the game,
  including editable IP/DNS and port fields and a live participant list.

## Builder â€” Fix standalone recompiler compilation

- In fixed_step.rs, retain SourceTick.draw in both feature configurations,
  because gameplay_timer_gate reads it unconditionally. Only the online
  feature constructs synchronized ticks, so the offline timer logic is
  unchanged. This fixes the E0609 during Update dev build 0.2.843.
- Checked rbo-recomp --tests separately (without online-experiment) and
  rbo-host-win32 --tests separately (with online-experiment), offline and
  locked. Both passed. The recompiler emitted an existing unused-method
  warning in rollback_snapshot.rs. No game build or launch was performed.

## Online â€” 0.2.843 timing correction

- Analyzed menu-v0.2.843-20261220-034633-e3321d6f. Vulkan selected
  Immediate. Over 48.391 seconds the session ran 119.67 APS (1% low
  46.78), 1,574.06 presentation calls/s (1% low 83.31), 4,390 unique
  presentations and 71,780 repeats. There were no predicted updates or
  rollbacks. Taberna peaked at 245.03 APS and gameplay at 189.25 APS
  during wall-time debt recovery; 1,738 ticks were recovered. Stage Select
  intervals ending in scene 6 peaked at 120 APS. The longest source
  simulation batch lasted 1,989.57 ms and the longest tick gap 1,998.73 ms.
- online_pacing.rs now admits at most one new simulation frame per pump.
  After a missed deadline is at least half a tick late, rebase the wall
  schedule and resume 120 Hz at the next period. No numbered simulation
  frame or synchronized input is skipped. Prediction rollback can still
  replay historical frames as a single GGRS request batch. The log records
  rebased_deadlines and rebased_wall_ms separately from net updates and
  rollback. After a stall, the cumulative wall-clock APS may be below 120;
  actual catch-up acceleration is avoided.
- rollback_process.rs removes the fixed gameplay 60 Hz draw parity.
  Each agreed tick can now generate a fresh source image, up to 120 per
  second at full simulation speed. Modern swapchain presentation remains
  independently uncapped; generating additional distinct images between
  source ticks would require independent rendering/interpolation. The
  additional source draw work needs live performance validation.
- callback_probe.rs avoids redundant solo GGRS polling between tick
  deadlines; multiplayer continues polling. online_diagnostics.rs reports
  the effective wall debt and the rebased time. Game protocol 000007
  prevents mixed draw contracts between peers.
- Separate runtime/recompiler and Windows host checks passed. Online
  tests passed (26, two opt-in tests ignored), and all 15 cooperative
  rollback tests passed. No game build or launch. Actual 120 APS stability and cross-PC start agreement remain pending.

## Storage maintenance â€” Ten developer builds

- Reduced the logical project size from approximately 103.73 GB
  (96.60 GiB) to 27.93 GB (26.01 GiB), measured after cleanup.
  The estimated logical reduction is 75.80 GB. The measured inventory
  and removal journals are local under out/maintenance/storage-20261220.
- Cleared reproducible Cargo targets and intermediate build scripts,
  retained the current Portable and standalone release, and removed
  obsolete personal build archives, older packages, and a byte-identical
  withdrawn opening copy. Preserved legacy experimental checkpoint
  archives, selected checkpoint symbols, diagnostic logs, tester logs,
  live configuration, data and update credentials.
- Archived historical ranking copies and generated output with content
  hashes and restoration indexes. The retired Portable 0.1.293 user data
  and updater files are in a verified local ZIP. The current Portable
  (0.2.8) and original installation were preserved.
- Restored five recent development builds from verified local archives,
  bringing the active history to ten (0.2.843 through 0.2.833, including
  distinct build IDs sharing a version). Retention now keeps ten active
  builds, preserves the previous active selection, and prunes verified
  personal archives only after rotation; historical checkpoint archives
  remain. Changed prepare_build_retention.py, retain_builds.ps1 and
  test_build_retention.py. Added restore_historical_output.py for
  hash-verified, non-overwriting restoration from local maintenance ZIPs.
- Ten retention tests passed. All ten executable hashes and generated
  source paths were verified. Builder and launcher validation modes
  passed on Windows PowerShell; the pinned offline Cargo dependency
  graph and read-only original executable hash were verified. Actual
  compilation was deliberately omitted. No gameplay launch, build,
  commit, remote change or release publication was performed.

## Online â€” 0.2.844 evidence, version agreement and local multiplayer testing

- Compared the completed solo 0.2.843 and 0.2.844 sessions. Mean presentation
  FPS increased from 1574.06 to 1907.46; 1% low FPS from 83.31 to 101.37;
  mean APS declined from 119.67 to 103.61; 1% low APS increased from 46.78
  to 56.25. Tavern peak APS fell from 245.03 to 120.00 and gameplay peak
  from 189.25 to 120.16. Stage Select peaked at 120 in both. The 0.2.844
  wall schedule rebased 631 deadlines (6731.737 ms), recovered zero, and
  recorded zero predictions and rollbacks. Gameplay averaged 100.10 APS,
  193.53 presentation FPS and 100.10 unique FPS. A second 0.2.844 log
  remained in the title and contains no online session.
- On returning to title the 0.2.844 session stopped at an unreviewed
  CreateFileA request. The original error did not identify its path.
  Recognize the seven optional original DemoReplay00..06 title probes
  as session-local absent files and report the rejected relative path on
  future unsupported requests. This is a bounded candidate fix; its
  relationship to the observed failure requires live validation.
- Protocol 000008 exchanges the selected launcher product version before
  admitting a guest. The host displays a mismatch and blocks Start Game
  until a compatible guest reconnects. Legacy protocol mismatches also
  block the lobby. Content and checkpoint agreements remain mandatory.
- The developer and packaged launcher support multiple processes. Each
  secondary instance uses its own configuration and diagnostic directory,
  without committing its saves to the primary profile or recovering those
  test saves on subsequent primary launches. Shared runtime leases still
  exclude updates/build selection while any instance is running. Version
  labels are passed from the selected developer or Portable runtime.
- Multiplayer GGRS checksums now cover every confirmed simulation frame
  instead of every 120 frames (120 times the previous check frequency);
  solo sessions have no remote checksum exchange. Full snapshot coverage,
  virtual time and the 120 Hz target remain. Real gameplay desync and
  checksum overhead still require testing across instances.
- 28 online unit tests passed, two opt-in benchmarks ignored, including
  mismatch/compatible reconnect, solo and two/three peer transport.
  Separate recompiler and Windows host checks passed. PowerShell syntax,
  launcher validation/layout and synthetic portable packaging including
  isolated secondary configuration passed. No new game build or launch.
- The development storage ceiling is now 50 GB unless justified by a
  documented technical requirement. Measured 30.64 GB during validation.

## Online â€” 0.2.845 two-instance start checkpoint

- Reviewed host menu-v0.2.845-20261220-144740-e6e7d727 and guest
  menu-v0.2.845-20261220-144801-a989722c. Both completed the lobby
  connection and got to the starting state agreement. The host rejected
  the checkpoint; the guest reported the corresponding rejection.
  No online simulation or rollback began. Kernel clock, identity pool,
  file handles and exchanged characters matched. Guest CPU/memory,
  graphics and audio did not. Guest regions 0047D000 (35,856,384 B)
  and 30000000 (67,108,864 B) differed.
- Protocol 000009 moves the multiplayer starting checkpoint from the
  locally animated title to the original tavern scene (4). The lobby
  initializes the reviewed source RNG at 0045F540/0045F590 using the
  common clock and resets title selection/idle fields. It drives the
  original title transition with neutral synchronized inputs and a
  bounded 180-tick prelude; optional title draws are suppressed.
- The rollback epoch starts at frame zero after the prelude, while the
  absolute virtual clock and worker wait deadlines stay continuous.
  Prelude graphics/audio commands remain speculative until both peers
  agree to the checkpoint and relinquish native execution ownership.
  The previous local snapshot can still be restored on rejection.
- At the tavern boundary clear only already-released guest storage;
  rewind stopped sound-buffer cursors using the confirmed native
  SetSoundPosition contract. Preserve active allocations, playing
  audio, PCM bytes and resource identities. The full state comparison
  remains mandatory. Added bounded 256 KiB memory group digests and
  local texture/PCM object digest records for any remaining differences.
- Runtime and host checks passed, standalone recompiler check passed,
  29 online unit tests passed (two explicit benchmarks ignored),
  including transport for two/three peers through the new prelude and
  deliberate checkpoint rejection with restoration. The title RNG and
  released-memory regressions passed. Actual game checkpoint equality
  remains pending the next two-instance user test. No game build or
  launch performed.

## Online â€” 0.2.846 two-instance start checkpoint

- Reviewed host `menu-v0.2.846-20261221-001358-cdd66156` and guest
  `menu-v0.2.846-20261221-001419-14cc6945`. Both attempts reached
  scene 4 after 60 prelude ticks and cleared 23,337,920 released bytes.
  Kernel, identities, graphics, files and characters matched. Audio
  and guest memory differed; the host rejected both attempts before
  gameplay. No online gameplay FPS, APS or rollback metrics are available.
- Sound 76000034 had identical PCM and looping/playing flags on both
  peers, but different playback cursors (18084 versus 43286, then
  7940 versus 33144). Synchronize surviving looping and stopped sound
  cursors before and after the multiplayer title prelude through the
  confirmed media journal, preserving active one-shot effects.
- Reset the reviewed title animation counters and divisor using the
  original initialization semantics at 0046B470 and 0046B490. The
  remaining guest memory divergence still requires live validation.
  Ten 256 KiB groups differed on both attempts: 0047D000, 004BD000,
  007FD000, 009FD000, 00ABD000, 0267D000, 30000000, 30580000,
  305C0000 and 30640000. 00D7D000 differed only on the first attempt.
- Protocol 000010 adds bounded loopback checkpoint diagnostics down to
  4 KiB pages and 16-byte spans, exchanging hashes only. Full state
  agreement remains mandatory. Changed runtime memory/snapshot,
  connection, rollback process, media resources and title seed logic.
- Runtime online tests: 29 passed, two explicit benchmarks ignored.
  Title seed test passed; host and standalone recompiler checks passed
  (existing unused-method warning in standalone configuration).
  The deliberate mismatch test verified a 16-byte differing span.
  No game build, portable update, or gameplay launch performed.

## Online â€” 0.2.847 two-instance start checkpoint

- Reviewed host `menu-v0.2.847-20261221-002842-a736024a` and guest
  `menu-v0.2.847-20261221-002912-815cc3c7`. The 60-tick prelude again
  reached tavern scene 4 on both peers. Audio now matches, as do graphics,
  kernel clock, identity pool, files and characters. Guest memory still
  differs across nine 256 KiB groups (previously ten consistently and
  eleven on one attempt), 18 pages and 40 merged 16-byte spans. The
  checkpoint rejected the session before gameplay, so online APS and
  rollback timings cannot be evaluated from these logs.
- Reviewed the source addresses associated with the reported spans.
  00410F90 and 00411030 store 180-entry rendering count histories, ring
  cursors and peak counts; 00413A90 increments the draw invocation count.
  Start a new statistics epoch before the multiplayer title prelude.
  0046DBB0/0047141C store a CRT wall-clock startup time; 0046C460 stores
  a local SYSTEMTIME. Use the shared UTC/local origins. 0046DAC0 uses
  a 28-byte MSG scratch record, and 0046DF56--0046E0A9 retain local mouse
  coordinates and events. Clear these records before synchronized input
  begins. Preserve the timezone cache result/key and synchronize only
  its unused seconds/milliseconds when the key matches the agreed UTC.
- Changed `title_settings.rs`, `rollback_process.rs`, `memory.rs` and
  `online_connection.rs`. Protocol 000011 adds a third bounded diagnostic
  round on loopback, identifying divergent four-byte words inside the
  existing spans. Remaining unidentified memory is compared normally.
- The online tests passed (29 passed, two explicit benchmarks ignored),
  and the title reset and calendar tests passed. Host type check passed.
  The intentional mismatch test reported the exact four-byte word.
  Actual checkpoint equality remains pending a two-instance game test.
  No game build, portable update or gameplay launch performed.

## Online â€” 0.2.848 two-instance start checkpoint

- Reviewed host `menu-v0.2.848-20261221-004058-2906f75c` and guest
  `menu-v0.2.848-20261221-004131-7e6b706e`. Both again reached scene 4
  after 60 prelude ticks and cleared 23,337,920 released bytes. Audio,
  graphics, kernel clock, identities, files and characters agree.
  Guest memory divergence shrank from nine groups / 18 pages / 40 spans
  to five groups / six pages / 17 spans, containing 35 differing words.
  The start agreement rejected the session before gameplay.
- 004331B0--00433362 and 0045E920/0045E8E0 identify the three physical
  input-history records at 00AE30A0 (stride 0x1D4). Reset their history
  and terminal sentinel using the original initialization values at
  multiplayer entry. Preserve binding headers and the synchronized
  controller path. This covers the 22 reported words in 00AE30CC through
  00AE35F8.
- Normalize the expired opening countdown at 0049409C, window-position
  coordinates at 004940B8/BC (004387A0), original QPC origin at 00A3C2B8
  (00412F9D), and the high-resolution auxiliary timer origin/carry at
  02686CC0/DC (0045FC60/0045F770). Preserve its period and mode.
- The old UTC cache key differed at 026AD1A0/A4. Protocol 000012 includes
  the host's CRT daylight status, so the original cache key and result
  can be initialized from the agreed clock. Added the site-specific
  00471492 virtual timezone lookup for later minute changes, preserving
  original daylight-result semantics; other timezone callers remain
  outside this reviewed contract. Host and runtime clock paths updated.
- The six differing heap words near 30000650 remain unidentified. Added
  loopback-only local allocation owner, offset and bounded candidate
  image-reference diagnostics for those words. Full state agreement
  remains required. No guest contents cross the connection.
- Changed `title_settings.rs`, `rollback_process.rs`, `online_connection.rs`,
  `memory.rs`, `rollback_snapshot.rs`, host `calendar.rs` and `lib.rs`.
  Online tests: 29 passed, two explicit benchmarks ignored. Title
  initialization and virtual calendar/timezone tests passed. Actual
  gameplay synchronization remains pending the next two-instance test.
  No game executable, portable, or release build was generated.
- Host and standalone recompiler type checks also passed. The standalone
  configuration emitted the existing warning about unused snapshot methods.

## Online â€” 0.2.849 two-instance start checkpoint

- Reviewed host `menu-v0.2.849-20261221-005344-d0be1991` and guest
  `menu-v0.2.849-20261221-005401-a290b74c`. Both completed the same
  60-tick transition to scene 4. Graphics, audio, clocks, resource
  identities, files and characters still match. The previously divergent
  physical-controller histories, opening counters, window coordinates,
  QPC sample and UTC calendar groups now match. The start still failed
  on five groups, eight pages, 15 spans and 37 differing words. Five
  groups/six pages/17 spans/35 words were reported by 0.2.848, so this
  latest capture is not a uniform reduction; heap divergence varies with
  local pre-session state. No online gameplay APS or rollback sample exists.
- 30000440 (257-byte allocation) matches the keyboard state allocated by
  00416600 and held by the 00416360 wrapper at 00D7C00C. 30000620
  (80-byte allocation) is the 00D7C010 mouse wrapper constructed by
  00415FA0/00416690. Clear both physical samples and the reviewed
  mouse position fields at multiplayer entry. Preserve vtables, device
  pointers, ownership and other mouse fields; validate wrapper types and
  allocation sizes before touching them.
- Most remaining words are outside requested heap extents or overlap
  allocation ends (e.g. the 50-byte objects and 20,238-byte allocation).
  Add allocator-aware clearing of only the alignment padding, preserving
  the entire requested payload. Clear quarantined storage before the
  prelude as well as after it so old title data cannot survive reuse.
  Record cleared padding bytes at the transition. Any remaining actual
  requested payload divergence still needs identification.
- 00AE3704 lies in the title background filename scratch record at
  00AE36E4, produced by 00430290 and consumed by 0046B510. Clear the
  discarded 260-byte record at the tavern boundary, after title teardown.
- Protocol 000013 splits diagnostic CPU and allocator hashes from the
  existing complete guest hash. The authoritative full-state digest and
  rejection on mismatch remain intact. Changed `machine.rs`,
  `title_settings.rs`, `rollback_process.rs`, `rollback_snapshot.rs` and
  `online_connection.rs`.
- 29 online tests passed (two explicit benchmarks ignored), and the
  title handoff and heap-padding lifetime checks passed. The host and
  standalone recompiler type checks passed (existing unused-method
  warning in standalone configuration). Actual two-instance gameplay
  remains unverified. No new game executable or Portable was generated.

## Online â€” first real tavern sessions and voluntary character catalog

- Reviewed the four newest local sessions: 005401-a290b74c (earlier
  checkpoint rejection), 010637-2c8eb204, 010743-a1f53ca2 and
  010806-fd54092c, all labeled 0.2.849. The three recent sessions passed
  the real starting checkpoint and advanced 3,568, 1,624 and 1,633
  simulation ticks respectively. Mean APS were 117.08, 118.82 and
  104.95; 1% low APS were 76.21, 86.13 and 88.53. No rollback loads or
  replayed updates occurred. The first session ended on the literal
  error "An agreed participant has not confirmed a character" at the
  tavern-to-stage-select gate; another later reported a disconnected
  participant. Actual combat has not yet been validated.
- The live stage-transition check now validates only characters actually
  confirmed by the original tavern, requiring at least one valid chosen
  character and rejecting slots outside the connected roster. An idle
  connected participant or a player still browsing has no mandatory
  selection. The original stage availability and gameplay logic remain.
- Removed the pre-lobby character slot field from the Host/Join dialog.
  Added the explicitly opt-in "Share my saved characters with the lobby"
  checkbox, unchecked by default. The user approved voluntary import.
  Protocol 000014 agrees on catalog counts, distributes the original
  fifteen shared slots fairly among importers (redistributing unused
  capacity), validates the exchanged records, and preserves stable roster
  order. If a catalog exceeds capacity, lowest original save slots are
  imported first. The original tavern can select or create characters,
  including in an empty catalog. Importing does not write local profiles;
  session save changes remain isolated. Invalid/unreadable saves are
  skipped with bounded diagnostics. No save data is sent without opt-in.
- Changed `online_dialog.rs`, `callback_probe.rs`, `online_connection.rs`,
  `online_character.rs`, `online_tavern.rs` and `rollback_process.rs`.
  Logged the number of connected and active players at the stage gate.
- 29 online tests passed (two explicit benchmarks ignored). Seven
  connection tests rerun successfully after expanding the catalog fixture
  to 15 imports with idle/non-importing peers, and the empty catalog lobby.
  Host and standalone recompiler checks passed (existing standalone
  unused-method warning). Real two-instance stage/gameplay test pending.
  No game build or portable was generated.

## Rendering performance â€” Mambo logs and source render kernels

- Reviewed `rbo_testers/Mambo-tester/logs.zip` and the latest PC archive.
  Mambo's latest complete gameplay session, 0.2.82
  `run-v0.2.82-20261219-190424-6d1e23c7`, averaged 61.819 FPS,
  22.035 FPS at the 1% low, and 119.990 APS. Stage 5 Area 4 averaged
  43.630 FPS / 12.543 low; Area 5 averaged 47.848 FPS / 13.458 low;
  Area 6 averaged 53.426 FPS / 20.473 low. The later 0.2.841 sessions
  contain title/intro only. Summed Vulkan CPU encode/submit samples in
  the long 0.2.82 run were 69.802 s over 1858.159 s logged wall time
  (3.76%, not GPU execution time). Recurrent CPU samples include matrix
  operations, x87 conversion, FOB and render-record preparation/sorting.
- Latest PC Online logs report 1324.30â€“1553.82 presented FPS but only
  104.5â€“118.8 distinct confirmed source images per second. Added explicit
  final `unique_fps` and `low_1pct_avg_unique_fps` and interval unique
  1% low to distinguish newly rendered source images from repeated
  presentations. No presentation cap change or simulation-rate change.
- 004461D0, sort at 00446260â€“004462DF: replace translated passes with
  bounded native passes. Preserve original signed comparison and immediate
  swaps (including equal-key ordering), final scratch triple, registers,
  flags, instruction budget and source block accounting. Stop before a
  requested internal checkpoint; fallback on aliases and invalid spans.
  Reviewed executable range SHA-256 and checked actual in-memory code
  generation using the original read-only executable.
- 00449080, reciprocal loop 0044908Fâ€“004490B6:
  fuse exact zero comparison, reciprocal and binary32 store. Hardware x87
  uses guest control-word precision/rounding and preserves virtual TOP,
  sticky exception flags, the observed FNSTSW value, and integer flags.
  Finite reviewed domain only; exceptional inputs retain scalar path.
- Release model benchmark, 512 sets of 40 render records each, actual
  source-equivalent scalar instruction sequence vs optimized kernel:
  21.932 ms -> 0.573 ms (38.28x). Reciprocal benchmark, 512 sets of 40
  vertices: 2.277 ms -> 0.960 ms (2.37x). These are isolated CPU kernel
  results, not end-to-end game FPS predictions. Differential tests cover
  signed keys, ties, partial slices, memory/register/flag/step accounting,
  and reciprocal x87 control words/status. Actual game performance needs
  the next user-built executable and equivalent Stage 5 Area 4/5 test.
- Changed `machine.rs`, `x87.rs`, `rbo-numeric-x87/src/lib.rs`, `aot.rs`,
  and host `online_diagnostics.rs`. Runtime Release differential tests,
  AOT hook generation test, host and standalone recompiler checks passed.
  No game build or launch performed. The 20x whole-game FPS target is
  unverified. Cross-mode character progression is deferred until the
  performance work requested first is validated.

## Rendering performance continuation â€” collection and batched reciprocity

- 004461F6â€“00446248 is the source render-record collection loop for up
  to 40 records before the reviewed sort. It checks occupancy and the
  special tag, then builds ordered triples of index, source pointer and
  depth key. Fuse a bounded prefix, preserving exact source ordering,
  special-record pointer, register/flag state, instruction and action
  budgets, and failure/checkpoint boundaries. Use contiguous checked
  memory spans and commit only actual output records. The AOT hook has
  a reviewed SHA-256 guard and in-memory original code-generation test.
- Extend 0044908Fâ€“004490B6 to batch up to 32 reciprocal vertices per
  checked source span. Maintain the exact guest x87 rounding and status
  after each vertex and return to the scalar path on unsupported input.
  Add low-cost render-kernel attempts/hits/source-unit counters to the
  existing sampled profile report, with no per-call clock reads.
- Latest Release test benchmark, 512 sets of 40 records/vertices:
  collection 0.684 -> 0.113 ms (6.06x); reciprocal 2.293 -> 0.514 ms
  (4.46x); sort 26.863 -> 0.780 ms (34.43x). The aggregate of these
  isolated test timings is approximately 21.21x and is not a measurement
  of whole-game FPS. Differential checks passed for collection, sort,
  reciprocal, CPU/register/flags, partial budgets and x87 status.
  Online regression suite passed 29 tests, two explicit benchmarks were
  ignored. Online unique-frame diagnostics test passed. No game build
  was generated. End-to-end FPS remains pending a real gameplay test.


## 2026-12-21 â€” Live client geometry and batched vertex offsets

- Reviewed the three latest developer sessions in `out/manual-tests/logs.zip`.
  v0.2.850 (Vulkan, 1024x768 windowed) reached Stage 1 Area 4: gameplay
  220.196 FPS / 81.192 low 1% FPS, 119.995 APS / 70.792 low 1% APS.
  Area 4 reached 240.840 FPS / 71.970 low 1% FPS, 119.989 APS / 72.020
  low 1% APS. Gameplay recovered 292 owed ticks and discarded none.
  Both v0.2.851 sessions selected 1920x1080 windowed and stopped at
  `00413EC1` (DrawSurfacePresent) on the diagnostic exact-size assertion.
  Neither produced comparable gameplay measurements.
- Live resizing now returns the actual client extent accepted by Windows.
  Modern graphics attach to that extent, log deviations, and defer zero-size
  attachment. D3D9 accepts the actual client as well; the frozen diagnostic
  preview retains its exact-size validation. Modified `callback_probe.rs`,
  `vulkan_session.rs`, and `d3d_targets.rs` in rbo-host-win32.
- The CPU profile repeatedly reports source-side transformations, matrix
  multiplication, x87 conversion, linked lists and FOB dispatch while Vulkan
  CPU encode/submit costs approximately 0.29â€“0.53 s per 10 s in late gameplay
  windows. This metric excludes GPU execution. Existing render-kernel hit
  counts: collect 1,673,034/1,930,633; sort 1,117,465/1,472,108; reciprocal
  3,146,837/3,241,640 across reported windows. These are sampled windows,
  not a complete GPU or per-frame attribution.
- Batch four vertices in 0044690Bâ€“00446926 within the existing guarded AOT
  hook. Inputs: EAX vertex pointer, ECX remaining count, global XY offsets
  at 0047A284. Effects: ordered XY stores at stride 32, exact x87 precision,
  registers, flags and instruction/action budgets; fallback at exceptional
  operands, inaccessible spans, aliases, slice/stop/checkpoint boundaries.
  High confidence from the reviewed loop and differential tests. Modified
  `machine.rs` and `profiling.rs`; new `vertex_offset_batch` counters record
  attempts, hits and vertices. No regenerated guest code is needed.
- Isolated Release microbenchmark with 400,000 vertices per trial:
  individual 51.93â€“52.07 ns/vertex, batched 27.94â€“29.90 ns/vertex (~1.80x).
  Runtime Release unit tests: 227 passed, 18 ignored; host test-target
  compile check passed. No game build or game launch. Actual window behavior,
  FPS improvement and rollback gameplay remain subject to user validation.
  Fixed timestep and the 120 APS simulation clock are unchanged. No tools
  were installed or configuration changed.

## 2026-12-21 â€” Temporary offline APS throughput experiment

- Enabled `UNLOCK_OFFLINE_APS` in `crates/rbo-runtime/src/fixed_step.rs`.
  Offline interactive scenes execute one source update and draw per advancing
  timer poll without waiting for the 120 Hz accumulator. Frozen or backwards
  clocks suppress updates. The simulation may therefore run faster than real
  time. Logos/opening and synchronized online source ticks retain their pacing.
  The standard fixed timestep remains available by restoring the switch to false.
- Fixed-step diagnostics report `target_aps=unlimited` for the experiment.
  Seven Release timer tests with `online-experiment` enabled passed, including
  capped pacing, uncapped gate behavior and synchronized scene transitions.
  No game build or launch performed; throughput remains to be measured by the user.


## 2026-12-21 â€” Restore 120 Hz and optimize five CPU paths

- Restored `UNLOCK_OFFLINE_APS = false` in `fixed_step.rs`. The original
  offline elapsed-time accumulator and synchronized online 120 Hz clock are
  active. The host has no software presentation-rate limit. Modern online
  backends retain independent confirmed-frame presentation; legacy D3D9 now
  requests immediate presentation when advertised, and can repeat an unchanged
  confirmed COPY backbuffer between simulation deadlines without readback or
  counting another unique source frame. A subsequent graphics request invalidates
  the repeat permission. Hardware/driver presentation-mode availability can
  still constrain the actual rate. Logos and opening keep source timing.
  Modified `callback_probe.rs`, `ddraw_session.rs`, `d3d_targets.rs`, and
  `d3d9_adapter.rs`; live D3D9 presentation requires a user test.
- Matrix multiplication at 004101D0/00410590/00410430: the fixed, validated
  plans may copy the surviving operand for an exact positive-zero identity
  matrix. The compile-time plan must have one identity term per output; finite
  bounds, signed-zero and downward-rounding guards preserve bits and x87 status.
  Other matrices use the existing ordered native arithmetic. Vertex transforms
  at 0040F7B5 reuse the physical x87 environment when the virtual precision flag
  is already sticky, avoiding redundant FNCLEX, with the bounded product and
  comparison domain limiting new exceptions to precision. C0/C2/C3 and all
  guest sticky bits retain their original meanings. Changes in
  `rbo-numeric-x87/src/lib.rs` and `rbo-runtime/src/x87.rs`.
- CRT conversion at 0047010C: move exceptional fallback out of the common
  finite conversion path and fuse signature-checked direct CALL/conversion/RET
  in callers. The source return address, four local stack words, flags, virtual
  x87 state, instruction count and action budget remain exact. A partial slice,
  checkpoint, unmapped span or fault falls back to the original CALL.
- FOB opcode fetch at 00428ADAâ€“00428AF3 and 00427B60â€“00427B78: validate both
  global pointers, dereferences and opcode before committing registers and CMP
  flags. Retain the original lifetime check at 00428D2C, branch targets and all
  opcode handlers. Entity/list traversal at 0043BEAEâ€“0043BEBC: walk up to 16
  links while validating each read and checking that the writable head slot does
  not alias a link; commit the final head, registers, flags and exact original
  instruction/action counts. Fallback on access faults and budget/checkpoint
  boundaries. Native hooks in `machine.rs`, SHA-256-guarded emission in `aot.rs`.
  `memory.rs` uses the checked scalar byte lookup for FOB and other reads even
  before any allocation has been released. `profiling.rs` includes FOB,
  entity-walk and conversion-call attempts/hits/source-unit counters.
  The decoded intervals and differential tests give high confidence for these
  bounded effects; gameplay frequency and end-to-end performance are unverified.
- Release microbenchmarks of eligible operations (before -> after): identity
  4x4 multiplication 47.82 -> 20.50 ns (~2.33x); vertex transform with sticky
  precision 51.24 -> 7.51 ns (~6.82x); fused CRT conversion call 18.41 -> 14.13
  ns (~1.30x); FOB fetch 17.63 -> 15.39 ns (~1.15x); 512-record traversal
  9.28 -> 5.53 ns/node (~1.68x). Standalone truncation arithmetic was effectively
  unchanged (~2.8 ns); its measurable gain comes from the fused call. These are
  isolated CPU timings, not measured gameplay FPS multipliers.
- Release runtime with online feature: 281 tests passed, 23 ignored (explicit
  benchmarks/fixtures). Numeric x87: 18 passed, one ignored. Generated AOT
  source for the reviewed paths and a conversion caller was type-checked against
  the current runtime using the read-only reference input (rustfmt was absent;
  rustc metadata checking succeeded). Host compile checks passed. No game build,
  original execution, publication, tool installation or configuration change.
  Project remained below 50 GB (~35.52 GB during verification). Regenerate the
  developer build to activate the AOT hooks; real FPS/APS and online visuals
  must be validated by the user.


## 2026-12-21 â€” Fix v0.2.853 startup FOB dispatch regression

- Latest developer session `menu-v0.2.853-20261221-144906-08236993`
  (Vulkan, 1280x960 windowed) exited with code 1 before the title at
  00427B6B: unmapped guest read 00000003+4, caller 00428B21, after
  821,905 instructions. No FPS or APS measurements were available.
- Confirmed the generated 00427B60 code executed the fused opcode prefix
  inside the scalar `step`, then unconditionally followed the scalar edge
  to 00427B65 even though the fused prefix had already produced the next
  branch destination. EAX contained the opcode 3 instead of the source
  pointer required by 00427B6B. The same emission defect affected 00428ADA.
- Moved both SHA-256-guarded fast returns to the generated block entry,
  before the scalar linked wrapper, in `crates/rbo-recomp/src/aot.rs`.
  Scalar fallback, exact opcode/flags, source instruction and action counts,
  and all original branch targets are preserved. Added entry-placement checks
  and actual execution of both generated functions using synthetic mapped
  FOB memory, four opcode cases per entry (including the upper limit), and
  both full and one-action slices. This reproduces the relevant dispatch
  boundary without launching the game. The generated-code Release test passed;
  the temporary native test executables were removed. The earlier type-only
  check could not detect this semantic defect. No game build or launch performed.
  User must run Recompile dev build to regenerate the corrected blocks.
  Gameplay and end-to-end FPS/APS validation remain pending.


## 2026-12-21 â€” Per-player character catalogs and confirmed local progression

- Game protocol 000015 replaces the shared fifteen-record capacity with
  fifteen original numbered slots for each of one, two or three owners.
  The lobby's voluntary import option uses the full local catalog, retaining
  gaps and exact local slot numbers. No preselection is required, and connected
  inactive players can still remain in the tavern without selecting a character.
  `online_connection.rs` agrees on the ordered catalogs and checks their hashes.
- The source loader at 0044E960 (caller 0044EA70, destination record at
  02657C88 + owner * 0x598), writer at 0044EAA0 (explicit player and slot),
  and deletion wrapper at 0044EBC0 resolve their original one-based filename
  requests to session-only virtual names 01â€“45. The global occupancy probe
  at 0044EC10 retains its owner-zero scope. The reviewed 00405AC7 comparison
  skips a same-number conflict between different owners only during the
  namespaced online source tick. The original 0â€“14 browsing/selection range,
  game records, 120 Hz fixed timestep, offline conflict check and mechanics
  are retained. The exact source frames were verified by running the generated
  loader, writer and deletion prologues against synthetic records up to the CRT
  formatting service. The writer's three numerical calls used inert cdecl
  fixtures for that stack-layout test. Changes in `online_character.rs`,
  `rollback_process.rs`, `fixed_step.rs`, and `aot.rs`.
- On closing a complete valid character save, the rollback-owned namespace
  records owner, local slot, prior decoded digest and updated file at the
  original tick. Only the local owner receives its write after confirmation.
  Rollback snapshots restore speculative changes; already-confirmed effects
  cannot be replayed to disk. Session character deletion remains isolated from
  the persistent profile. The host commits confirmed progress atomically in the
  same profile used by offline character reads; an independent slot or recovery
  file preserves a conflicting update if the intended slot has changed or is
  occupied. The original installation remains read-only. Diagnostics report save
  or recovery status without logging character contents. Files changed in
  `callback_probe.rs`, `character_saves.rs`, `configuration.rs`, `lib.rs`, and
  `online_dialog.rs` of the host crate.
- Additional local test instances now reserve persistent Player 2 and Player 3
  profiles. Each is seeded from the primary profile once, and later launches
  restore its own saves; the developer runner exports character saves for these
  independent profiles, while the Portable retains them in UserData/LocalTests.
  Recovery files from developer runs are copied to the corresponding profile.
  Previous isolated test directories and the primary profile are preserved.
  Modified `session_process.ps1`, `run_current_test.ps1`, `portable_runner.ps1`,
  `prepare_session.py`, and `character_profile.py`.
- Verification: Release runtime suite with online support passed 283 tests
  (23 ignored), including real loopback transport for two and three peers
  exchanging 30/45 catalog records, and synthetic owner-specific saves at
  the same local slot with restoration and duplicate-commit prevention.
  All six host character tests passed, including offline readback, original
  source protection, conflict fork and full-profile recovery. Generated AOT
  source checks and compiled synthetic source formatter fixtures passed.
  Four Python character profile tests passed, including three independent
  profiles reopening with different progression. PowerShell parsed all three
  runner scripts and exclusive leases selected/reused both secondary profiles.
  Synthetic Portable creation/update/PrepareOnly validation passed, including
  reopening the second profile and retaining its changes independently.
  Read-only examination of the four existing developer character saves found
  four valid envelopes. No actual game build, launch, release, or publication.
  Real tavern selection, character creation/level-up in gameplay and visual
  acceptance require the user's next Recompile dev build and tests.

## 2026-12-21 â€” Restore the common initial Online render state

- Both 0.2.855 local two-instance logs established the lobby, then rejected the
  source start checkpoint before the tavern. The comparison isolated one
  four-byte difference at 00808CC0; CPU, allocator, clock/kernel, graphics,
  audio, files, character state and object identities agreed.
- Read-only inspection of the original executable identified 0040D320
  (finish_vertex_element_array), which toggles the word with XOR 1. This
  presentation history can differ after independently rendered title screens.
  Reset it when the synchronized title epoch begins, alongside the already
  reviewed render counters, in rbo-runtime/src/title_settings.rs.
- The focused title boundary regression test passed. The full state comparison
  remains mandatory. Seven connection tests and the explicit TCP/UDP probe
  for two and three local peers passed. No game executable was rebuilt or launched. Character
  selection redesign is deferred until the connection is stable in actual
  two-instance and separate-computer tests.

## 2026-12-21 â€” Remove the experimental Online catalog exchange

- Two 0.2.856 Online sessions started successfully but reported zero imported
  characters. The unchecked lobby option replaced the local catalog with an
  empty session store. Both local profiles still contain all four original
  saves, with hashes matching their completed session exports.
- Removed the lobby import checkbox and remote catalog preparation from the
  live route. Read each original local slot through the normal UserData save
  resolver, retaining empty gaps and original filenames. Protocol 000016
  transfers only a catalog digest; no character file bytes are exchanged in
  the live lobby. The offline save path and local data are preserved.
- Until a new independent multiplayer selection design is ready, multiplayer
  tests may start only when the local catalogs match. Divergent catalogs receive
  an explicit error before native handoff. Online solo confirmed writes can
  persist to the original local slot; multiplayer test writes remain session
  local to avoid assigning another player's changes to local data.
- Updated online_connection.rs, online_character.rs, online_dialog.rs
  and callback_probe.rs. Regression fixtures cover sparse local slots,
  solo persistence, mismatching profiles, and two/three peer transport.
  Runtime suite: 285 passed, 23 ignored. Windows host cargo check passed.
  No game build or visual test was performed.

## 2026-12-21 â€” Pass the active version through legacy Portable runners

- Mambo's latest available ZIP session is 0.2.842 and ended normally after
  the host rejected its initial checkpoint. A later screenshot shows Online
  rejecting a missing product version before making a connection.
- The signed update channel replaces the UI and active game executable,
  while existing runner scripts may predate RBO_PRODUCT_VERSION. Verified
  that the local installed Portable runner does not set this variable.
- The Play handler in scripts/rbo_launcher.ps1 now supplies
  RBO_PRODUCT_VERSION from Get-LauncherBuildVersion before launching the
  runner. The generated Portable UI resolves this from the active core or
  base package metadata, so the next ordinary signed launcher update also
  fixes old runners. The current runner still sets its own verified version.
- Parsed the source and generated signed launcher scripts. A synthetic
  legacy runner and nested child inherited both the updated version 0.2.856
  and the original package version 0.2.8. No game build, Portable creation,
  tester log modification, GitHub publication, or gameplay launch performed.

## 2026-12-21 â€” Independent local characters over P2P (protocol 000017)

- The 0.2.857 host and Mambo used identical executable hashes, but their
  distinct character catalogs were rejected before native Start Game. Restore
  a bounded catalog exchange over the existing lobby TCP connection, without
  a cloud service, additional port, checkbox or preselected character.
- Each participant automatically reads its 15 original local slots. The host
  attributes received records to the agreed connection roster and relays
  each validated, ordered catalog. All peers check a single combined digest,
  including owner and original slot. Empty catalogs and gaps are allowed.
  A two-player session holds 15 remote slots; three-player sessions hold 30.
  Remote data stays in memory. Maximum payload per remote player is 21,660
  character bytes, excluding small protocol headers.
- Session files retain the original source menu indices and use owner
  namespaces for the reviewed formatter (0044E980/0044EB2C/0044EBDB).
  The original global first-slot and count probes (0044EC1B/0044EC4E)
  retain their player-one scope. The latter caller is now explicitly handled.
  The 00405AC7 conflict and 00405C2E cross-player refresh comparisons use
  the existing namespaced source-tick hook, permitting the same local slot
  number to refer to separate records. Verified the new instruction bytes
  against the read-only source executable. Offline comparisons are unchanged.
- Source SystemData (004318B0, 00431740/00431760) stores the last selected
  local slots and nine game-system fields at 00AE2ED8. At multiplayer start,
  choose each owner's first occupied slot (or slot one if empty) and use
  the host's nine system words inside the common simulation. No participant's
  system data file is modified. Full initial state agreement remains mandatory.
- Existing confirmed write journal only persists updates attributable to the
  local roster owner, through the normal Single Player character profile.
  Same-slot writes on remote peers remain session-only. Conflicting local
  writes retain the existing spare-slot/recovery behavior. Solo Online uses
  its original local slots. Online deletion remains session-only.
- Added lobby progress/error, catalog record count, selected local slot,
  and confirmed owner save diagnostics without logging character contents
  or IP/DNS inputs. Changed online_connection.rs, online_character.rs,
  online_tavern.rs, title_settings.rs, rollback_process.rs, fixed_step.rs,
  callback_probe.rs, online_dialog.rs and the guarded AOT emitter in aot.rs.
- Verification: runtime suite passed 285 tests (23 ignored), including
  synthetic owner-specific confirmed writes and distinct two/three peer
  transport. The full-capacity transport fixture exchanges 30/45 records,
  with all connected owners confirming their own slot 15 in the source
  driver fixture. All eight non-ignored connection tests passed again.
  Six host character tests passed with sequential execution; synthetic
  persisted records are readable offline and preserve conflicts.
  Reviewed generated AOT dispatch paths passed the read-only-source fixture
  using the compiled test runtime. Actual gameplay on different computers
  and live character progression remain pending user validation.
  Project logical storage after verification: 38.07 GB (35.45 GiB).
  No game executable, Portable, release or publication was produced.

## 2026-12-21 â€” Cross-computer title checkpoint correction (protocol 000018)

- The 0.2.86 host and Mambo agreed on the executable, six character records
  (four host and two guest), CPU, allocator, resource identities, graphics,
  audio, files and virtual clock. The initial guest memory differed in four
  groups: 0047D000, 009FD000, 0267D000 and 30000000. Both ended normally
  before the tavern. No progression was written; the host's four local saves
  matched the preceding export.
- The remote logs contain group digests, not individual divergent words.
  Source inspection identified additional local-only fields within those
  groups. Reinitialize the retired intro storage 00494048..004940A3:
  00401DD0 initializes three scalar fade objects and 00401E00 controls the
  intro. All direct aligned references are in the intro code before
  00402C48. Preserve the adjacent configuration bytes.
- Rebase the old presentation timestamps 00A3C290 and 00A3CB4C
  (00413CC9, 00413D8D) to the agreed QPC/media clock. The auxiliary
  elapsed sample 02686CB0 (0045FC60) and transient QPC scratch pairs
  0269EA70 and 0269EAA0 (0045F700, 0045F930) now also use that clock.
  Retain the original period and the existing origin/carry reset.
- Clear the local keyboard and mouse acquisition/mode fields initialized by
  004162B0 and updated by 00416420, in addition to their samples. Reapply
  physical-input cleanup at the original tavern boundary. Preserve the
  source vtables, native handle identities, buffer pointers and sizes.
  Changes in title_settings.rs and rollback_process.rs run only at the
  synchronized multiplayer entry, before the agreed native handoff.
- Expand the bounded checkpoint diagnosis to actual non-loopback connections
  in online_connection.rs and memory.rs. Batch range requests for the three
  diagnostic rounds. Page and 16-byte span digests locate the mismatched
  ranges. Each remote peer logs its own four-byte digests locally; its
  connection sends an acknowledgement, never the individual word contents
  or their hashes. The agreed complete checkpoint remains mandatory.
- Verification: 285 runtime unit tests passed (24 ignored). The explicit
  non-loopback TCP/UDP fixture separately passed, localized a synthetic
  four-byte disagreement on both ends and rejected the mismatch. The Windows
  host cargo check passed. The source
  title fixture verifies the added rebases and preservation of device
  pointers. Exact attribution of any remaining real differences and live
  entry to the tavern still require another developer/tester session.
  No game build, Portable, release, or GitHub publication was produced.

## Public release preparation

- Document base-game-only support, experimental 16:9 and the current Online
  startup limitation in the public README.
- Use the public RBO-Rebuilt GitHub Releases API for launcher update checks.
  The launcher opens the matching release page for setup. The existing
  Portable installation and UserData remain available during migration.
  Installed legacy tester launchers require a one-time update or migration.
- Handle Alt+Enter in the native game window and restore its previous
  window placement on the next press. The toggle is session-local and uses
  borderless fullscreen without changing the monitor display mode.
- Exclude embedded artwork from standalone setup and include non-ignored
  compiler modules in the local source kit. Translate setup and recompilation
  errors into English.
- Validate the Windows host with cargo check and parse the updated PowerShell
  scripts. Actual display switching and a fresh setup installation still
  require Windows gameplay validation.

## Builder release publishing and live launcher news

- Publish Release validates a standalone installer from Release and uploads it to a draft before making the release public.
- The launcher displays the latest public release notes or the changelog from GitHub. The packaged changelog remains available offline.

## Release log privacy and issue forms

- Standalone releases declare game-only diagnostics. Release logs omit the hardware inventory, operating system version, GPU name, and adapter memory budgets.
- Use the Bugs or Performance form to attach UserData/logs.zip. Hardware specifications are optional and appear only on the Performance form.

## Standalone installation destination feedback

- Check that the selected installation folder is empty before starting the standalone compilation worker. Keep the failure message in the launcher so the user can select another folder.
- Guard timer cleanup when an asynchronous launcher request has already finished.

## Install into a folder with existing files

- The standalone launcher installs into the selected folder, preserving unrelated files and existing UserData. If a game file would overwrite an existing file, the installer reports the conflicting path.

## Keep the standalone launcher responsive during recompilation

- Poll compilation progress and completion from the main window without running a nested event loop.

## Standalone launcher artwork and Play action

- Package the nine supplied gallery images as launcher artwork and copy them into the installed launcher.
- Enable Play in the same standalone launcher after recompilation and remember the selected installation for the next launch.

## v0.2.9

This Windows preview is the starting point for the public changelog. It supports the base campaign of *Ragnarok Battle Offline*. Support for the three expansions is planned for a future release.

### Setup and launcher

- The standalone installer includes the tools needed to recompile the game on a 64-bit Windows PC. You need your own supported copy of the original game.
- Select the original `rbo.exe` and an installation folder, then click **Build**. The launcher shows the current step, progress, and an estimated time remaining.
- You can install into a folder that already contains files. Setup preserves existing files and reports any path it would otherwise overwrite.
- **Play** becomes available in the same launcher after recompilation. The launcher remembers the selected installation.
- The launcher includes the **Artwork** gallery, **Settings**, **Check for Updates**, and **News & Updates**. When an update is available, the launcher opens its GitHub release page.

### Gameplay and display

- The game retains its original Japanese text and presentation. A native localization tool is planned so the community can create translations using the original assets and typography.
- Local multiplayer supports up to three players on one PC, with configurable keyboard and controller bindings. Controller compatibility varies by device.
- Vulkan, Direct3D 11, and legacy Direct3D 9 are available. The launcher offers windowed, borderless fullscreen, and fullscreen modes, plus an aspect ratio lock.
- **Alt+Enter** toggles between windowed and borderless fullscreen. Native widescreen **16:9** is experimental.
- After the opening, the simulation targets **120 updates per second** independently of the rendering rate. Performance and stability still vary by system.

### Reporting bugs and performance problems

Enable diagnostic logs in **Settings**, reproduce the problem, and close the game. Attach `UserData/logs.zip` from the installation folder to a [Bug report or Performance report](https://github.com/D4rkFl4sh/RBO-Rebuilt/issues/new/choose). Include the release version and the stage, area, or menu where it happened.

## Refresh the v0.2.9 development assessment

- Update the README badge to v0.2.9 and regenerate the weighted status bars from the existing rubric.
- Record validated window resizing and local three-player play, replay feedback, and evidence from standalone installation and public distribution. Expansion and performance scores were not reassessed.
- Verified that the generated README, status report, and progress bars match the assessment.

## Update installed Portables from GitHub Releases

- The launcher downloads a compatible release installer from the Update button and checks its SHA-256 against GitHub release metadata.
- Setup recompiles in the existing installation, verifies the new files, and switches the package manifest after installing the runtime. Existing UserData stays in place.
- Verified download checks, managed-file replacement, and rollback after a locked-file failure with local fixtures. A published updater and a tester run are pending.

## Ignore local saves when validating a standalone installation

- Exclude the original copy's DATA/SaveData directory from the standalone installer inventory. Older manifests with those entries also skip them during setup.
- The tester's v0.2.9 installation failed on ArenaInfo. The v0.2.9 installer manifest contained seven local SaveData entries. Verified that these entries are excluded while packed resources and the opening retain their checksums.

## v0.2.91

### Build fixes

- Fixed a setup validation error that could prevent recompilation of a supported copy of the game.

### Portable updates

- Use **Update** in a compatible Portable launcher to download the release and recompile in the same installation folder. If the launcher cannot find your original copy, select its `rbo.exe` when prompted.
- To upgrade from **v0.2.9**, select **Update** in the launcher, then download and run the new setup. Setup offers **Update** for your existing installation. If it cannot find the folder automatically, select the folder that already contains your Portable.

## Migrate existing Portables to GitHub Releases

- Published a signed launcher-only migration to the 30 legacy update branches. The migration switches future checks to the public GitHub Releases feed.
- Downloaded the published payload and verified installation with the legacy updater. The existing UserData fixture was preserved. No game build or public release was created.

## Upgrade Portables that predate v0.2.9

- Register the RBO-Rebuilt launcher alias only after verifying it against the original launcher in the installed inventory. This lets the already-published v0.2.91 installer recognize the alias.
- New setup code reuses byte-identical files and can replace aliases linked to a verified legacy launcher. Conflicting unmanaged files remain protected.
- Verified the migration using the v0.2.91 installation worker and a simulated v0.1.293 Portable. Changes are local and the public installer was not replaced.

## Replace release files when upgrading an existing Portable

- When a supported Portable is selected for an in-place update, setup replaces files included in the verified release even if the previous inventory did not list them. Saves, logs, and other existing UserData remain in place.
- A new installation still refuses file collisions. If an update fails during replacement, setup restores the files it already replaced.
- Tested the legacy launcher conflict, a modified runtime file, and a locked manifest in a local fixture. No installer was generated or published.

## v0.2.92

Fixed an issue that prevented older tester releases from updating through the new repository.

## v0.2.94

- Fixed a setup issue that could interrupt recompilation when the extracted launcher was missing.
- Setup now verifies installation files before compilation and reports the missing file if a required input is unavailable.

## Native 16:9 corrections for View Ranking and Stages 1â€“3

- Route source scene 10 through the same scrolling-background presentation as the title. Keep ranking tables and navigation in their original layout.
- Reuse matched original landscape textures at their source scale for Stage 1 Area 3 left and Area 6 right, Stage 2 Area 8 left, and Stage 3 Areas 3 and 8 right and Area 9 left. The extension carries the adjoining texture coordinates and interpolated depth.
- Restore the original right-side actor rejection in Stage 2 Area 2 while preserving the wider scenery. No changes to the original enemy activation, camera zoom, radar, or level bounds.
- Verified presentation and landscape unit tests, offscreen ranking coverage, shared Vulkan and Direct3D 11 edge rendering, and Windows host compilation. Live visual validation is pending. Stage 7 Area 1 is deferred.

- Temporary English Bash comparison uses the original Agi stat label, with a font fallback.

## Local font simulator

- Added RBO-FontLab.cmd, tools/font_lab.py and tools/font_lab.html. Exempted the launcher in .gitignore and documented presets in LOCALIZATION.md. Generated ignored out/FontLab.html from local assets. No game build or configuration changes.
- Exercised ten sample renders with a Node canvas buffer stub. Browser display, downloads and in-game matching remain unverified.

## FontLab lowercase alignment

- tools/font_lab.html now preserves the original stat bearings. tools/font_lab.py uses PointLeft for f and t and skips blank cells. Updated LOCALIZATION.md and regenerated the ignored preview. Node buffer checks passed for 26 lowercase letters, eight native masks in both Agi profiles and ten samples. No game changes or visual test.

## English tavern and skills typography

- Updated crates/rbo-host-win32/src/vulkan_session.rs, tools/font_lab.html and docs/reverse-engineering/LOCALIZATION.md. MS_G24 menu at 16 px, wider Player in control prefix, PointLeft f/t and area sampling for all skill profiles. Retained the validated name commands.
- Locked offline host check and ten FontLab buffer samples passed. Regenerated local FontLab. No game build. Verify the new prefix UV bounds, cursor clearance and lettering in game.

## PointLeft comparison and dialogue profiles

- Added SLOT O/T to vulkan_session.rs and tools/font_lab.py, MS_G10 and DF_SOUW5_22W1200 decoding, two provisional profiles and glyph attribution in tools/font_lab.html. Added opt-in RBO_PROFILE_FONTS in title_settings.rs. Documented in LOCALIZATION.md.
- Checked the original letter masks, 12 FontLab samples and lowercase regression with Node, and offline host type checking. No game build. Dialogue attribution and runtime tracing need gameplay verification.

## HUD after leaving the English tavern

- Fixed stale translated LOBBY.IMG reuse in crates/rbo-host-win32/src/vulkan_session.rs. Invalidate on release, clear and pixel writes and check both atlas signatures even on a cache hit. Added a recycled-ID regression case with matching dimensions and different content.
- cargo check --tests --offline --locked -p rbo-host-win32 passed. No executable built or launched. Regression test type-checked only. Confirm the HUD after entering Stage 1 Area 1 from the tavern and after returning and re-entering.

## FontLab title reference selector

- tools/font_lab.py reads four local base TITLE.IMG rectangles. tools/font_lab.html lets the user select the comparison independently of the editable sample. Documented in reverse-engineering/LOCALIZATION.md. Regenerated ignored out/FontLab.html.
- Node canvas stub checked four nonempty 208 Ã— 32 references, Online defaults, profile reset and 12 samples. Browser visuals pending. No game build or changes to original files.

## Dialogue location audit

- Documented player and Stage 1 FOB literals in reverse-engineering/LOCALIZATION.md. Local ignored out/dialogos.csv indexes Japanese candidates from packed originals, excluding loose patches. Both supplied phrases matched. Runtime source selection and exhaustive coverage unverified. No build.

## Runtime player bubble translations

- Added player_dialogue.rs and wired machine.rs and aot.rs for 54 English WIP lines before bubble layout. Documented in LOCALIZATION.md. No changes to source assets, launcher, or Original mode.
- Checked all 378 indexed player occurrences against 54 keys, no overlaps in indexed stage text, and glyph availability and slot bounds. Offline cargo check with test targets passed. Unit tests type-checked only. No game build or in-game validation. rustfmt unavailable.

## FontLab player dialogue and legacy Portable review

- tools/font_lab.py reads the runtime catalogue and original Japanese glyphs. tools/font_lab.html adds the MS_G10 player profile with paired previews. Documented in LOCALIZATION.md. Regenerated ignored local preview and verified 54 pairs, 13 profiles and four title references using Node buffer checks.
- Checked v0.2.95 public asset digest against the local installer, inspected its upgrade guards and checked version ordering for 0.2.31. No tester installation, game build or publication. Exact tester error unknown.
