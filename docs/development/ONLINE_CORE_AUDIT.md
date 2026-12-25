# RBO-Rebuilt — Online core audit



Scope is the identified base executable, SHA-256

`961d917fd9c0391763c319bc1421b0a5b93a5acce2d76ab769f7164da49ccdb3`.

The original installation is read-only. Names describe observed behavior;

they are provisional reverse-engineering labels.



## ON01 — Tavern and input



| Address or field | Observed behavior |

| --- | --- |

| 0043960E | Title requests scene 4 (tavern). |

| 0043934C, 00439352 | Tavern reset and initialization. Scenes 4 and 5 share the initialization branch. |

| 004397F2 → 00408C70 | Tavern update dispatcher. |

| 00408B60, 00497254 | Tavern substate dispatch. |

| 00408230, 00497D20 | Initial join-screen substate dispatch. |

| 0040828E → 004052F0 | Poll and incorporate players. |

| 00497D48, 00497D4C–00497D54 | Joined-player count and three independent join flags. |

| 00405306 → 004377B0 | Read held/edge input for a physical slot. Bit 0x10 is checked at 0040530E. |

| 00405313, 00405321, 00405326 | Original join presentation notification, count increment and joined flag update. |

| 00405370 | Wait until at least one participant joined and all three Button 1 held flags clear. |

| 00405031, 00404E60, 00497D28 | Set countdown to 120 source counts and decrement it to zero. The wall-clock duration of this substate still needs live observation. |

| 004082DA → 00405C60 | Consume the join flags and initialize character selection only for occupied slots. |

| 00494200 + slot × 0x1018 | Three original selection records. Offset +0x44 is a per-player selection state. |

| 004322F0, 00432310, 00AE2F10 | Logical-player to input-slot map and its input lookup. |

| 00437750, 00437790, 004377B0 | Advance button history, read the edge mask, read held-or-edge mask. |



The earliest safe candidate for automatic online incorporation is the call to

004052F0 within the join-screen state. In online mode, provide the accepted

participant slot mask to this specific join poll so the original join path

updates its count, flags and presentation. Keep the release guard and original

slot initialization intact. Exclude physical local P2/P3 input from online

slot assignment. ON06 retains the original countdown and its held-button release guard after

confirming the online participant set. Offline uses

the existing poll exactly as today.



The audit script ran four bounded emulation cases with the join notification

stubbed: one join, incremental join without counting an existing player

twice, all three join, and unrelated buttons do not join. These confirm the

join flags and count only. Real presentation and the full state transition

remain unverified.



## ON02 — Character ownership and stage eligibility



00408100 iterates three selection records and invokes the original per-slot

selection state handlers. 00407320 checks confirmation input and calls

00405AA0 before storing the selected character index through 0044E720.

00405AA0 checks other slots for an already selected index. The local index

namespace can collide when different computers both select their own slot 1.

Online selection therefore needs an explicit session identity for each local

character, plus an isolated mapping into the original three guest records.

Do not replace the original duplicate check with a blanket bypass.



Stage Select is scene 6, requested at 00439803 and updated at 00439892.

0045D290 initializes stage availability by invoking 0044E6B0. That predicate

iterates three character records, skips the -1 unoccupied identifier and calls

0044E680 for each occupied player. It rejects a stage if any occupied player

fails the original per-character check. Five bounded emulation cases confirmed

the predicate for one, two and three players and the two rejection cases.

The enclosing 0045D290 routine also calls 004317D0 at 0045D2C6 and applies a

stage limit. Preserve this extra condition and the existing stage table rather

than reimplementing availability as only a minimum stage number.



Persistence currently uses the isolated local configuration root. In the

Win32 host, character_saves.rs owns opaque character files indexed 01–99,

validates local paths/handles and commits buffered writes. The replay and area

record services maintain local ranking, replay and AreaRecordTime data.

Full character file contents are not a suitable network payload. Next, isolate

the guest character record fields read by selection, progression and gameplay

and define a bounded versioned exchange format. Apply final confirmed rewards

only to the participant who owns the corresponding local save, with durable

idempotence across retransmissions and rollback.



## ON03 — Determinism, initial structural findings



| Component | Current implementation and required work |

| --- | --- |

| Simulation pacing | fixed_step.rs uses host QPC debt at 120 Hz, permits catch-up and discards discontinuities. Online ticks need an explicit deterministic session frame clock; host time can continue pacing presentation. |

| Random streams | AOT identifies clock-mixed seed generation at 0045F540, player seed storage at 0045F590 and stream reads at 0045F620. Seed and snapshot all simulation-relevant streams; classify visual-only random draws. |

| Guest CPU | Machine contains registers, flags, instruction pointer, FS, x87 state and allocator state. The existing CPU context snapshot is diagnostic metadata and lacks the complete x87 and memory state. |

| Guest memory | Memory owns variable-sized regions, allocation and release/quarantine metadata and host caches. Texture snapshots only cover texture bytes. A full snapshot needs guest bytes and structural state with reproducible cache rebuilding. |

| Native threads | SharedMachine uses Arc/Mutex ownership; thread contexts have independent registers, FPU and stacks. Native scheduling and outstanding host calls are not captured by a memory copy. Establish a safe tick boundary and account for asynchronous mutation. |

| Host clocks and I/O | NativeHost supplies GetTickCount, QPC and timeGetTime, and manages file, window, input, audio and graphics services. Classify which return data affects simulation; use deterministic inputs and suppress/reconcile side effects during reexecution. |

| Persistence | Character and ranking writes presently execute as ordinary local services. Buffer speculative side effects; commit only confirmed outcomes with session/operation identities. |

| Graphics | Separate backends own host objects and presentation caches. Compare simulation hashes under different graphical backends before declaring renderer independence. |



The initial ON03 audit was structural. A live two-instance, equal-input state hash

comparison is still required to establish determinism. Do not serialize OS

handles, native pointers, timers, diagnostics or graphics caches as simulation

state. First implement a bounded offline snapshot experiment at a verified

source tick boundary, then measure restore/replay costs before choosing the

rollback window or network library. Existing native threads and side effects

are the main unresolved boundaries.



### ON03 follow-up — bounded deterministic evidence



The reviewed RNG dispatch at 0045F620 was exercised for 192 calls across

three streams, covering both observed branches. Two isolated executions

with identical starting data returned identical outputs and RNG pages on

every call. Perturbing the seed changed outputs. Restoring the original

RNG page and repeating the sequence reproduced every result.



The initialization path 0045F540 calls the GetTickCount import at 0047A0D4.

Controlled API replies confirmed that equal clock values generate equal

seeds and different clock values produce different seeds. A shared seed

and deterministic game-time contract are therefore required for online play.

These isolated results do not establish the determinism of a complete

gameplay session. Targeting actual game execution still requires a trace at

the verified tick boundary and comparisons of the same scene and input

stream across two independent instances.



### ON04 — reference snapshot and restoration



The Rust runtime now has an in-process, import-free snapshot prototype in

`crates/rbo-runtime/src/rollback_snapshot.rs`. It includes guest region

bytes, region permissions and released ranges, CPU registers, flags, PC,

FS, exact x87 stack/control/status, allocation metadata and logical counters.

Restore reconstructs memory indexes and discards host scratch caches. The

canonical SHA-256 digest is for this isolated state, not the live network

protocol. Active texture/audio leases, worker mappings, native imports,

host service history and live sessions are rejected explicitly.



The reference test checks equal input streams, changed input divergence,

snapshot restoration, corrected replay and allocator quarantine and FPU

preservation. The original full-copy baseline measured 10.882 ms to capture

and 13.154 ms to restore 67,200,132 mapped bytes.



Snapshots now share immutable 4 KiB region-relative pages through a grouped

copy-on-write page table. Guest memory retains its contiguous representation.

All guest write paths track dirty pages once a snapshot exists. Capture copies

only pages whose bytes changed, including across page boundaries; restoration

reuses matching mappings and copies only divergent pages. Allocation layout,

permissions, quarantine and derived cache invalidation are preserved.

The first capture creates the full baseline (26.774 ms in the following run).

The history shares unchanged pages and groups between frames and branches.



Debug fixture, 24 samples per case, distributed page writes, measured separately

from state hashing and gameplay:



| Changed pages | Copied payload per operation | Capture p95 (ms) | Restore p95 (ms) |

| ---: | ---: | ---: | ---: |

| 1 | 4 KiB | 0.030 | 0.021 |

| 16 | 64 KiB | 0.080 | 0.036 |

| 64 | 256 KiB | 0.258 | 0.087 |

| 256 | 1 MiB | 1.728 | 0.319 |

| 1024 | 4 MiB | 1.472 | 0.755 |



For contiguous 1024-page writes, capture p95 was 0.902 ms and restore p95

was 0.518 ms. Payload statistics exclude shared reference metadata. The

runtime library suite passed 219 tests (14 ignored), including all write

paths, identical-byte writes, mapping changes, and restoration of a retained

17-snapshot history with divergent branches. Full-state hashing still scans

all guest bytes. The 8.333 ms budget at 120 APS includes simulation,

capture and any replay work. The synthetic measurements establish snapshot

cost only; live-game determinism, memory dirty rates, side-effect boundaries,

history limits and replay timing remain to be validated. The prototype is

not enabled in normal gameplay.



### ON05 — rollback library selection and isolated integration



The reference projects were reviewed for their approach to adding netplay to

an existing title:



- [MK-3D-rollback](https://github.com/Jstackzz/MK-3D-rollback) combines

  static recompilation and SDK replacement, with GGPO or GekkoNet in its

  documented native roadmap. Its local game-data build model is especially

  relevant to RBO-Rebuilt.

- [SF4 Ember Netplay](https://github.com/Confetti3/SF4-Ember-Netplay)

  demonstrates version-compatible rooms, invitations and controller-first

  menus. Its game-specific integration is a reference for session UX.

- [Timestone](https://github.com/tilderain/Timestone) demonstrates a

  reverse-engineering-led rollback mod, in-game online menu and desync

  investigation. Its game-specific memory layouts do not transfer to RBO.



| Candidate | Integration fit | Decision |

| --- | --- | --- |

| [GGRS](https://github.com/gschup/ggrs) (MIT/Apache-2.0) | Native Rust, ordered save/load/advance requests, configurable simulation tick rate, P2P, two or three slots, custom transport and sync tests | Selected for isolated integration |

| [GGPO](https://github.com/pond3r/ggpo) (MIT) | Established C++ SDK, examples include three-player sessions; requires native interop and callback state ownership | Keep as comparison |

| [GekkoNet](https://github.com/HeatXD/GekkoNet) (BSD-2-Clause) | C/C++ SDK; prediction, stress testing, statistics, replays and sparse saving; needs native interop | Keep as comparison |

| Custom rollback | Maximum control, but prediction, synchronization, transport, rollback and test infrastructure must all be maintained here | Defer |



GGRS has the closest fit to the Rust guest dispatcher and page-sharing

snapshots. No measured comparative network or runtime benchmark establishes

a speed advantage over GGPO or GekkoNet. Version 0.11.1 is pinned in

Cargo.lock; newer 0.12 and 0.13 releases declare Rust 1.87, above the workspace

minimum of 1.85 (the installed pinned toolchain is 1.100.0). The 0.11.1

prototype was verified using the installed toolchain; Rust 1.85 compatibility

has not been separately tested. Dependency notices are retained in

THIRD_PARTY_NOTICES.md and third_party/licenses.



The optional runtime feature `online-experiment` exposes online.rs.

GGRS's frame rate uses the same 120 Hz constant as the offline fixed step.

The initial experiment uses two ticks of input delay (16.67 ms) and an

eight-tick prediction window (66.67 ms). Those are provisional values, to be

tuned against measured latency and actual reexecution cost. Each advance

request must execute exactly one guest logic update. Saving and restoring

use the ON04 snapshots, stored as local shared references. Replayed updates

are counted separately from new logical time. Snapshot payloads are never

passed to the transport.



The adapter establishes the baseline before ticking, checks the expected

frame and input count, refuses disconnected slots, and invalidates itself

if an ordered request fails. It records capture, restore, replay, hashing,

simulation and copied-byte costs. Full-state diagnostic hashing is opt-in;

the fast path must gain a verified live deterministic checksum before

online play is enabled. GGRS P2P time synchronization and prediction-window

limits may require waiting for remote input. A production scheduler must

retain pending logical ticks rather than invent inputs or discard updates,

poll while waiting, and preserve the original 120 Hz target when caught up.

A network stall or insufficient CPU throughput can still reduce delivered

updates per second. Rendering and local menus cannot drive the simulation

clock.



Reproduce with the isolated library tests:



```powershell

cargo test --offline --locked -p rbo-runtime --features online-experiment --lib online::tests -- --nocapture --test-threads=1

```



- Two- and three-player synchronization tests passed with checksums and

  forced reexecution.

- Three in-memory P2P participants processed 120 logical ticks each. Messages

  were withheld for four ticks (equivalent to 33.33 ms of simulated time),

  then delivered. Eight extra updates were replayed. The full final state

  hashes of all participants matched a reference execution with the same

  delayed inputs. The isolated run measured p95 0.029 ms and maximum

  0.187 ms per participant's session advance and request batch, excluding

  diagnostic full-state hashing and initial snapshot creation. The complete

  library suite passed 222 tests, with 14 ignored; its concurrent run

  measured p95 0.053 ms and maximum 0.165 ms. The tests run as fast as possible

  and do not establish live wall-clock delivery of 120 APS.

- Invalid player counts, mismatched request completion and a tick that

  performs no logic update are rejected. Offline cargo check also passed.



The remaining integration requires live service and thread boundaries,

deterministic clock/RNG and resource identity, a canonical efficient

checksum, side-effect suppression during replay, verified input assignment,

an authenticated and bounded real transport, version and content handshake,

network time synchronization, memory limits for retained history, and

host-mediated tavern/progression ownership. Only after those are implemented

should the Online menu start a real session. No game executable was built.



### ON06 — agreed tavern seats and character identity



The optional online experiment now connects the GGRS session builder to an

ordered two- or three-participant roster. The host supplies the order, with

the host in slot zero, and each participant sees its own local handle while

all other handles are remote. The current model assigns one controller to

each peer; mixed local/remote couch participation is outside this experiment.

The selected physical controller is independent of the agreed player handle.

A duplicate peer address, invalid address, missing local member or invalid

slot count is rejected.



Additional original base-game boundaries:



| Source address / record | Verified role and integration seam |

| --- | --- |

| 00437250–004372F5 | Initializes the fourteen button flags (0x0001 through 0x2000) |

| 004371ED | Stores the final polled mask in history record +4; replace all three slot masks after the complete poll |

| 00D7BFF4, 00D7BFFC, 00D7C000 | Three history pointers, held-mask array and number of initialized input slots |

| 00437750–0043778A | Original previous/edge update; leave previous history intact for rollback |

| 00408289, 00497D20 = 4 | Join poll substate; inject Button 1 only for missing accepted participants |

| 00405370 and 00405020 | Original held-input release check and countdown; retain both |

| 00405C60 | Original selection initialization for occupied slots |

| 004059F0–00405A10 | Character browsing wraps through indices 0–14 and invokes the original load |

| 0044E960, 0044EA70 | Original local save loader, checks magic, record length and integrity; copies the accepted 0x598-byte record |

| 02657C88 + slot × 0x598 | Loaded character record; first dword -1 denotes an unoccupied character |

| 00407335, 00407343, 00407367 | Before conflict check, rejected branch, and immediately after successful index store |

| 0265734C + slot × 4 | Original stored selection index, -1 until selected |

| 00405C06 | Cancellation clears selected index |

| 00406059 → 0044EAA0 | Original save boundary; session index must be mapped to its owner's local slot before any confirmed persistence |

| 00439803 / 0044E6B0 | Tavern-to-Stage Select transition and original per-character stage eligibility |



online_tavern.rs provides the roster builder, checked fixed-size input

routing, join pulses, selection plan and character source resolution.

It writes only the two input masks per original slot, leaving previous-mask

history and original join flags/count untouched. The third slot receives

neutral input in two-player sessions. It rejects mismatched counts,

unsupported bits, aliased destinations and invalid original memory before

performing any write. The original menu-owner assignment remains the source

of logical input routing.



Each participant can choose from the original fifteen local save indices.

The immutable selection plan records the owner, local save number and

SHA-256 of the loaded character record. Local/remote source resolution is

explicit; a remote choice cannot be mistaken for a local file with the

same number. The virtual index is the agreed guest slot (0–2). After the

record's digest and selection boundary are checked, the guest cursor is

temporarily translated for the existing duplicate check and selected-index

store. Restore the browsing cursor immediately after the original store or

rejection; the stored guest index remains distinct. Stage transition

validation requires each occupied slot to be selected and the unused

slot to be empty. Original stage availability and the extra stage limit

remain in the original functions.



The initial ON06 prototype received already-agreed choice metadata, not game

save files. A complete live character exchange still needs a reviewed,

bounded field schema and validation of remote character values, per-owner

browsing/file virtualization, cancellation and reselection coordination,

confirmed save routing and durable progression commits. The current digest

identifies a loaded record but does not validate an untrusted record's fields.

Both the guest input and confirmation methods are isolated integration seams;

the actual live dispatcher and Online UI cannot call them yet because ON03/04

live determinism and native service boundaries remain outstanding.



Verification:



- The read-only executable audit verifies 50 instruction anchors and six

  scene dispatch entries. Bounded original x86 probes for two and three

  participants verify the edge update, simultaneous join, release guard,

  occupied selection initialization, duplicate index rejection, distinct

  virtual index acceptance and original logical input lookup. Presentation

  calls are stubbed in these probes. The prior five stage predicate cases

  and RNG probes still pass.

- Rust tests check local/remote seat mapping, neutral unused input,

  all-or-nothing input validation, same-number character saves, selection

  rejection and digest mismatch, transition eligibility, and 120 GGRS

  logical ticks with ordered inputs for both two and three slots.

- The ON05 three-peer delayed-input test now obtains its handles from the

  tavern roster, replayed eight delayed-input updates and matched the reference

  state. The full runtime suite passed 227 tests (14 ignored); the offline

  locked cargo check also passed. No game executable has been generated.



### ON07 — paced network impairment and rollback benchmark



The optional online core now has a monotonic 120 Hz pacer in

online_pacing.rs. It computes the number of due logical ticks from elapsed

session time, retires a tick only when GGRS advances to a new frame, and

keeps an input sample fixed until that frame advances. Replay updates are

separate from new logical time. Catch-up attempts are bounded to four per

pump, with remaining debt carried forward. Network polling continues during

prediction stalls and GGRS wait recommendations. A confirmed-frame gate

suppresses redundant advance/save requests when the prediction horizon is

exhausted and confirmed input has not progressed. Disconnects, checksum

mismatches and invalid request sequences invalidate the experimental session.

The finite-session upper bound is fixed at startup.



The roster builder accepts agreed prediction/input-delay parameters before

session start. The standard configuration remains 8/2. Two further

experiment presets are 14/4 (HIGH_LATENCY) and 20/12 (HEAVY_LOAD).

At 120 APS these represent 66.67/16.67 ms, 116.67/33.33 ms and

166.67/100 ms respectively. Input delay is an additional simulation input

delay, not total device-to-screen latency. All peers must agree on these

values before starting; live negotiation is pending.



Reproduce the deliberately ignored, wall-clock benchmark in a single test

thread:



```powershell

cargo test --offline --locked -p rbo-runtime --features online-experiment --lib on07_network_benchmark -- --ignored --nocapture --test-threads=1

```



Method: each GGRS session uses a 64.1 MiB isolated guest memory fixture,

a deterministic changing input stream and 480 logical updates per peer over

four scheduled seconds. Two or three peers are advanced sequentially on the

same host thread. The custom in-memory message transport delays, reorders

and drops messages using a seeded loss/jitter model and the real monotonic

clock. Clean synchronization precedes the impaired data phase. No external

network traffic, UDP serialization, rendering, original game logic, device

input latency or live services are measured. The regular workload writes to

64 distributed guest pages plus a state page per tick; stress writes to

256 plus the state page. Full-state hashes and initial snapshots are

outside the timing interval. After the four-second deadline, the harness

allows up to five more seconds to recover any owed updates and confirm input.

All eleven cases completed all 480 ticks per peer and matched an independent

full-state hash after the neutral input tail. The measurements are short

Debug fixture runs, not statistical guarantees or estimates of the original

game's actual dirty-page rate.



Configured one-way delay/jitter/loss: clean 0/0/0, moderate 20 ms ±5 ms/1%,

harsh 50 ms ±20 ms/5%, stress 90 ms ±25 ms/8%. The following values are

observed data-phase measurements from the post-gate run. One-way latency

includes actual queue and poll time; jitter is the mean absolute difference

in delivered one-way latency between successive packets on each directed

link. RTT is the mean of nonzero GGRS ping samples. APS is the minimum

peer's completed ticks at the scheduled four-second deadline divided by four;

the worst one-second count is the minimum across peers and intervals.

Gap p99 measures the interval between first-time completed simulation ticks,

excluding replay ticks. A few milliseconds of deadline polling variance

can move one tick across an adjacent one-second interval.



| Scenario | Peers | Prediction/delay | Mean one-way (ms) | RTT (ms) | Mean jitter (ms) | Loss (%) | APS | Worst 1s | Gap p99 (ms) |

| --- | ---: | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |

| Clean | 2 | 8/2 | 0.59 | 1.00 | 0.22 | 0.00 | 120.00 | 120 | 9.83 |

| Moderate | 2 | 8/2 | 20.59 | 41.88 | 3.96 | 1.22 | 120.00 | 120 | 10.11 |

| Harsh | 2 | 8/2 | 50.87 | 104.88 | 14.32 | 4.98 | 120.00 | 120 | 12.29 |

| Harsh | 2 | 14/4 | 50.83 | 88.88 | 14.10 | 4.92 | 120.00 | 120 | 10.76 |

| Clean | 3 | 8/2 | 0.78 | 1.17 | 0.34 | 0.00 | 120.00 | 120 | 9.68 |

| Moderate | 3 | 8/2 | 20.58 | 40.83 | 3.89 | 1.08 | 120.00 | 120 | 9.84 |

| Harsh | 3 | 8/2 | 51.12 | 103.83 | 13.82 | 4.86 | 119.75 | 119 | 26.75 |

| Harsh | 3 | 14/4 | 51.00 | 106.92 | 14.13 | 4.92 | 120.00 | 120 | 11.15 |

| Stress | 3 | 20/6 | 100.56 | 205.42 | 17.08 | 7.49 | 106.25 | 104 | 48.92 |

| Stress | 3 | 20/10 | 93.20 | 175.79 | 17.56 | 7.52 | 120.00 | 119 | 16.35 |

| Stress | 3 | 20/12 | 91.79 | 177.46 | 17.43 | 7.57 | 120.00 | 118 | 15.93 |



Rollback cost is the wall-clock time of a session advance/request batch

that includes a restore (protocol work, incremental snapshots, synthetic

simulation and restoration). Replayed updates are summed across peers.

Maximum depth is the number of reexecuted updates in a single batch.

Copied MiB is cumulative snapshot payload across all peers and includes

repeated capture/restore, rather than memory resident at one time.



| Scenario | Peers | Prediction/delay | Replayed | Max depth | Rollback p95 (ms) | Rollback max (ms) | Copied MiB | Peak owed ticks |

| --- | ---: | --- | ---: | ---: | ---: | ---: | ---: | ---: |

| Clean | 2 | 8/2 | 0 | 0 | 0 | 0 | 243.23 | 1 |

| Moderate | 2 | 8/2 | 695 | 6 | 0.967 | 2.505 | 419.70 | 1 |

| Harsh | 2 | 8/2 | 1871 | 7 | 2.298 | 4.678 | 719.82 | 8 |

| Harsh | 2 | 14/4 | 1139 | 12 | 1.803 | 2.682 | 532.43 | 1 |

| Clean | 3 | 8/2 | 0 | 0 | 0 | 0 | 364.85 | 1 |

| Moderate | 3 | 8/2 | 1371 | 5 | 0.714 | 1.851 | 712.96 | 1 |

| Harsh | 3 | 8/2 | 4420 | 7 | 1.737 | 2.728 | 1507.43 | 32 |

| Harsh | 3 | 14/4 | 2651 | 11 | 1.673 | 3.147 | 1037.96 | 1 |

| Stress | 3 | 20/6 | 2819 | 19 | 10.349 | 18.974 | 4276.63 | 56 |

| Stress | 3 | 20/10 | 1381 | 19 | 4.845 | 16.681 | 2832.01 | 8 |

| Stress | 3 | 20/12 | 396 | 19 | 4.557 | 16.959 | 1840.15 | 7 |



The 3-peer harsh 8/2 run before the confirmation gate made 1,219

unsuccessful attempts; the post-gate run made 80 and skipped 1,298

redundant polls while continuing transport servicing. These are different

wall-clock runs under the same configured impairment, so the comparison

is approximate. The 14/4 run then avoided stalled attempts and reduced

p99 gaps from 26.75 to 11.15 ms. In the 256-page stress case, increasing

input delay from six to twelve ticks reduced replayed updates by 86% and

cumulative copied payload by 57%. Capture-batch p95 fell from 5.776 to

1.772 ms. The six-delay run completed its debt at 4.433 s; the twelve-delay

run at 4.005 s. Every case matched the reference, including the one unable

to meet the wall-clock deadline. A longer prediction window still permits

costly deep rollbacks: the observed 16.959 ms maximum is longer than the

8.333 ms tick budget. The 20/10 profile offers a smaller 83.33 ms input

delay with more replay overhead. Use the standard profile on good links

and negotiate a higher-delay profile only where warranted by measured

network and CPU conditions.



GGRS 0.11.1 allocates prediction+1 snapshot cells. At the regular

workload, 8 and 14 predicted ticks could retain about 2.03 and 3.55 MiB

of extra changed page payload respectively (260 KiB per adjacent snapshot),

besides a shared baseline and active guest memory. At the stress workload,

20 predicted ticks can retain about 20.08 MiB of extra page payload

(1,028 KiB per adjacent snapshot). These are history payload estimates,

excluding page-table/allocator metadata and transient references. Process

RAM/VRAM consumption was not measured here. Live deterministic services,

real network/transport handshake, authentication, mixed controller routing,

and gameplay measurements are still pending. The tests do not demonstrate

constant 120 APS on the real game under arbitrarily high latency or load.



### Online title integration — direct-IP connection test



The title's Online page now adds Host Game and Join Game, followed by Back

to Title. These labels are baked into the existing original font texture

and drawn by the reviewed title hook; the original Start Game, View Ranking

and Exit paths remain intact. The title extension uses a balanced synthetic

host request at the confirmation boundary 0046C0A5 and resumes the original

0046C13B epilogue. The native Windows session opens an owned setup dialog

without retaining a guest or host-object borrow. A cancellable worker owns

the connection; the UI thread receives progress and result messages.



The current dialog runs a connection test:



- Host selects a specific local IPv4 address and port (TCP and UDP use

  the same port), two or three participants and agreed timing profile.

- Join supplies the host's IPv4 address and port. The host coordinates

  the ordered GGRS roster over a bounded TCP control exchange. Each

  participant binds a local UDP endpoint; peers exchange GGRS messages

  directly, with a per-session randomly generated token and accepted

  endpoint filtering. This is for trusted LAN or direct VPN routing.

  NAT traversal, relay, cryptographic peer authentication and actual

  game build/content compatibility checks remain pending. The synthetic

  protocol checks its own version.

- The same ON05/06/07 session roster, page-sharing snapshot bridge and

  monotonic pacer run 600 isolated updates at the 120 Hz target. The

  final state digest is exchanged over TCP and compared against an

  independent reference. The dialog displays tick completion, APS,

  sampled peak RTT, replay count, maximum rollback cost and match status.

  The test sends no original character files, game state or assets.

- Cancellation or completion closes the control and UDP sockets as the

  worker exits. The actual title can be resumed after closing the dialog.



Reproduction (localhost TCP and UDP, actual OS sockets, no game process):



```powershell

cargo test --offline --locked -p rbo-runtime --features online-experiment --lib real_udp_probe_two_and_three_players -- --ignored --nocapture --test-threads=1

```



The original-source-independent local probe passed for two and three

participants, each completing 600 synthetic ticks at 120 APS and matching

the final digest. Sampled peak RTT was 3–4 ms in the first run. There were

no replays on this local run; ON07's delayed-message cases separately

verify rollback behavior. The title hook tests cover navigation, three

additional quads, balanced cleanup, and service suspension/resumption.

Windows host and recompiler test targets passed offline cargo check.

The full Rust library suite passed 229 tests (16 ignored, including the

separately executed real socket and impairment benchmarks). Visual and

multi-computer acceptance require the maintainer's next build.



The Windows host now enables the optional online-experiment dependency

so the title can invoke the probe. The locked GGRS dependencies were fetched

into the developer Builder's external Cargo cache. Standalone release

packaging checks the current lock against its offline vendor bundle and

refreshes missing dependencies in temporary packaging storage when the

developer requests a release. No game build or installer was generated.



**Live gameplay gate.** ON03/04 still explicitly reject the live Machine:

it contains imports, asynchronous native worker contexts, host clock and

presentation state, audio/graphics leases and persistence effects that

are outside the isolated snapshot. Restoring only guest memory would

leave these effects inconsistent and risk divergent gameplay. The current

menu therefore does not start the tavern/gameplay online. Before enabling

Start Game for a connected session, verify the deterministic guest/host

tick boundary, native worker and asynchronous service state, deterministic

RNG/clock substitution, live input sampling at the reviewed ON06 hook,

validated character record exchange, and confirmed-only side effects.

Then connect the actual scene dispatcher to the rollback pacer and test

the two/three-player real game, including local pause menus. The probe does

not freeze or alter a running combat session because it is reachable only

from the title.



## Reproduction



```powershell

python scripts/audit_online_contracts.py --source "<original game>/rbo.exe"

```



Uses the project's installed PE parser, Capstone and Unicorn. Verifies the

source hash, 50 instruction anchors, six scene dispatch entries, four isolated

join cases and five isolated stage predicate cases. No source files are written,

no game process is started. Full character layout, real timer duration,

expansion-specific logic, result ownership and online rollback are pending.



## Cooperative execution checkpoints and the 0.2.8 connection test



Reviewed the ten newest developer sessions in the existing diagnostic archive.



| Session start (local) | Version | Result | Gameplay mean APS | Gameplay 1% low APS |

| --- | --- | --- | ---: | ---: |

| Dec 19 01:08:21 | 0.2.8 | Host/Join modal crash | — | — |

| Dec 19 01:02:09 | 0.2.8 | Host/Join modal crash | — | — |

| Dec 19 00:34:52 | 0.2.8 | No recorded fault | — | — |

| Dec 18 23:56:00 | 0.2.8 | Join modal crash | 119.991 | 71.540 |

| Dec 18 23:55:27 | 0.2.8 | Host modal crash | — | — |

| Dec 18 19:21:29 | 0.2.66 | No recorded fault | 119.962 | 66.042 |

| Dec 14 00:54:38 | 0.2.359 | No recorded fault | 119.983 | 66.960 |

| Dec 14 00:53:41 | 0.2.359 | No recorded fault | 119.914 | 60.851 |

| Dec 13 20:03:50 | 0.2.352 | No recorded fault | 119.992 | 70.523 |

| Dec 13 19:57:53 | 0.2.352 | No recorded fault | 119.974 | 72.927 |



All four faults report an unmarshalled Windows message 0x0121 (WM_ENTERIDLE)

while the modal connection dialog is active, with return address 0046C13B.

The notification carries a native window handle. The callback filter now

handles this notification on the host side. The title Host/Join sentinel

addresses have also been moved away from the guest worker return sentinel.

The maintainer successfully connected to a remote tester. The current dialog

runs a 600-tick synthetic connection probe and closes the transport. It has no

live Start Game transition because the running guest and native services are

not yet owned by the rollback session.



The optional cooperative rollback owner in rollback_process.rs uses the

existing source dispatcher and guest worker contexts. Each checkpoint includes

main and worker registers, x87 state, FS/TEB, memory mappings, stacks, allocator,

pending imports, logical events and thread handles, exit codes, wait deadlines,

and the virtual clock. Worker scheduling uses bounded slices in fixed slot order.

An exited worker can be restored with the original stack and TEB mappings.

The virtual clock advances one 120 Hz tick per accepted update. Read-only

resource handles preserve their identity and logical cursor, including reopened

handles and invalidation of prefetch buffers. The source resources must remain

immutable. Reopened files are checked against local size and modification time.



GGRS consumes and restores these checkpoints through its ordered requests and

the existing online pacer. Unsupported host effects and native memory leases

are rejected. The cooperative owner requires a fresh service boundary. It

cannot yet adopt the existing native process. Native DirectSound worker,

Direct3D/Vulkan resources and COM identities, window/input services, mutable

save data and confirmed side effects still require integration. The actual

source scene tick boundary, live title-to-tavern handoff, remote character

exchange and resource compatibility handshake remain unverified. Local pause

presentation must also be isolated from the shared simulation.



Controlled tests exercised worker restoration (including a pending wait and

x87 context), logical events, resource cursor restoration, and two/three-player

GGRS reexecution. Incremental checkpoint timings from a Debug fixture with a

waiting worker, excluding the initial full capture and checksum:



| Changed pages | Capture p95 | Restore p95 |

| --- | ---: | ---: |

| 64 (256 KiB) | 0.176 ms | 0.079 ms |

| 256 (1 MiB) | 1.619 ms | 0.438 ms |



Paced in-memory peers completed 120 updates in 1000.346 ms (two players,

three replayed updates) and 1001.057 ms (three players, five replayed updates).

Both matched the independent reference state with no remaining update debt.

These are fixture measurements. Live combat and native service restoration

have not been measured. No game build or visual test was performed.



## Native media and synchronized lobby handoff (December 19)



The live-game protocol now has its own version marker (`RBO-GAME--000001`).

The previous diagnostic probe continues to use its original marker. A game

lobby establishes an ordered TCP/UDP roster, agrees on a caller-supplied

content fingerprint and a reviewed title checkpoint, exchanges only the

explicitly chosen character files, agrees on their decoded record digests,

and synchronizes a cooperative GGRS session. The connection retains its

TCP control streams and UDP transport. The pacer drives the cooperative

execution at 120 Hz, commits native presentation through the confirmed input

frontier, and propagates disconnect or transport errors.



At the suspended Online title service, a one-use authorization from the

lobby can resume the original Start Game case at 0046C0C1. This follows the

original title fade, then the return-2 branch at 0046C2CD and scene request

00439604–00439618. The adapter does not write a synthetic scene ID. Actual

online menu integration still requires the running process ownership handoff.



The source profile's character format is exactly 1,444 bytes. The original

loader at 0044E960 checks magic 0x00100001, 0x598 encrypted record bytes, the

seed and an integrity word. Source 00460190 decrypts each little-endian dword

using the RNG at 0045F5D0, accumulates its wrapping sum and compares it against

the final XOR mask at 0044EA30. The Rust equivalent validates the full envelope

and rejects the unoccupied record marker. The independent read-only audit

verified 57 instruction anchors and tested five synthetic records against the

actual source cipher using Unicorn. A separate read-only scan found 289 saved

file instances of the expected size in previous developer sessions, all with

matching source integrity. No character contents are included in the report.

Authentication and semantic validation of gameplay fields require separate checks.

The lobby requires a local validation callback to accept the exact decoded

record. Remote character field constraints and a real source-loader validation

run remain necessary before public multiplayer acceptance.



The session exposes the agreed files under virtual slots 01–03, with a

snapshot-owned read-only handle table and cursor. Slot attribution follows the

roster, so local save 01 on each PC can be uniquely referenced. The original

character loader can read the ordinary filename through this virtual file

namespace in session memory. The confirmation adapter also

supports the virtual browsing index directly. The native selected-character

entry uses the existing local save overlay and closes the file handle after

reading the sole selected slot. Confirmed progression routing remains pending.



For already established native media resources, speculative simulation now

records ordered `Request` commands instead of submitting them to the devices.

Retained frame snapshots share the command payloads through reference-counted

storage. A rollback replaces speculative commands; confirming a frame submits

its operations once. A failed native submission invalidates the session and

prevents a restore that could replay partially committed effects. The logical

checkpoint excludes the locally confirmed presentation frontier from the

cross-peer digest. Native graphics command context contains the original

scene, camera and per-draw metadata, rather than consulting a later speculative

stack. The Windows adapter routes confirmed commands to the existing graphics

and DirectSound services and the modern renderer consumes the captured metadata.

The ordinary offline renderer retains its original path.



The supported media subset covers existing device/surface/sound-buffer IDs,

render/texture state, transforms, viewport, target/texture binds, draw, clear,

copy, present and playback controls. Full GPU and native audio resource restoration remains pending. Allocation and release, texture/PCM locks,

readback, streaming worker and notification timelines, and logical playback

status remain outstanding. The Windows registry checks for active native worker contexts, audio streams,

notifications and locked buffers or graphics resources before adoption. Native

media submission has passed compile checks, but no graphics device, sound

output or live game was run during these tests. Real combat APS and the effects

of confirmed-only rendering latency remain unmeasured.



The current Online UI remains a connectivity probe because its native title

session owns live audio, message and graphics services that the cooperative

execution owner cannot yet adopt. The playable Start Game action remains gated on that handoff.

The new game lobby, virtual character namespace, original title transition and

Windows confirmed-media sink are the integration seams for the eventual live

handoff. The source tick/input seam, remaining native resource contracts,

confirmed persistence, local pause and gameplay acceptance are outstanding.



A repeated three-peer transport test exposed a late-input race: the network's

confirmed frame can move during polling before the guest has applied the

resulting rollback. The pacer now separately tracks an exclusive applied

confirmation frontier, updated only after successful execution of the GGRS

request batch. Confirmed native commands are released through that frontier.

The test performs one additional normal reconciliation tick after 120 timed

updates and all inputs for those updates have arrived, then compares the

complete guest state. Retest measured 119.64–119.79 APS including final network

confirmation, zero pending ticks, and equal states for two/three local peers.

The media regression also verifies that a native submission failure cannot be

retried by restoring a checkpoint across the confirmed frontier.



The diagnostic probe also reconciles its final input before reading its frame-600

checkpoint, preserving the existing wire format and reported tick count. The

final game-lobby retest compares the corrected frame-120 checkpoint rather than

an unreconciled predicted state. Two/three-player real localhost transport

completed the 120 timed ticks at 118.73–119.76 APS including confirmation, with

zero outstanding debt. The full runtime suite after the confirmation fix passed

242 tests (16 ignored). The subsequent final transport and host compile checks

passed as well.

The existing diagnostic probe was retested separately with two and three

localhost participants. Every participant completed the 600 measured updates

at 120.0 APS and matched the corrected checkpoint.



## Native worker and mutable-media handoff (December 19, second session)



The native worker registry now parks guest execution cooperatively at a

translated block or pending Win32 wait. Long waits are sampled in the existing

25 ms slices. Parking publishes the complete Context, pending typed service,

and remaining timeout; cancellation resumes the same wait. Commit joins the OS

entries while retaining their guest stacks and TEBs. The cooperative execution

owner adopts these contexts and the original thread token allocator, including

already-completed handles. The event registry preserves manual/auto-reset modes

and samples pending signals after the guest worker park. Named events and

retired-but-running workers require additional ownership contracts. ClockOrigin

preserves the selected QPC numerator/frequency and the two millisecond origins,

advancing the logical clock at 120 Hz. A canonical clock/RNG starting state must

still be established between real peers.



The native source-file registry remembers open file identity and share flags

without extra file-stat calls on the normal loading path. At handoff it forks

immutable open assets, retaining guest tokens and logical cursors. Source file

metadata and the local resource policy are checked before reopening. Both

parties must still agree on the original resource content fingerprint.



The new online_resources.rs owns logical texture and PCM contents. Mutable

textures use shared immutable payloads and the original 124-byte descriptor.

PCM data shares 4 KiB pages; an unlock copies only modified pages. Duplicate

sound buffers share their sample group while playback position and volume remain

independent. Rollback includes resource identity allocation, logical locks and

owned guest shadow mappings, PCM play/stop state, sample-clock remainder and

virtual notification positions. The original import decoder continues to read

and write guest lock spans. A resource update becomes a local native command

only when the input frontier has been reconciled. The command journal also

records texture/secondary sound create and release, sound duplication and

notification identities in source order. The native Vulkan texture registry and

DirectSound adapter consume confirmed changes, with exact identity verification.

Native pointers remain under Windows ownership. Legacy D3D9 texture capture,

GPU render-target readback and native primary/root/device lifetime transitions

remain separate contracts.



PreparedOnlineHandoff parks workers, captures the native media shadows and

notification metadata, records the event state and forks open immutable files.

Dropping the preflight guard resumes the original workers. Commit transfers the

same SharedMachine and source dispatcher to RollbackExecution. The native entry

points must have exited before that owner advances. The cooperative owner has

an entry into the original Start Game title branch through the agreed lobby

permit and suspended source service. This code is an explicit integration seam.

The existing title UI still runs its connection probe. Live resident driver

ownership, deterministic source window/message and input services, exact scene

tick checkpoints, synchronized timer/RNG baseline, and confirmed save effects

remain prerequisites for the playable Online Start Game action. Active native

media position and timing have not been verified across real peers. The game

was not launched during this work.



Validation:



- A Windows native worker blocked in WaitForSingleObject was parked, resumed

  after cancellation, parked again and transferred to the cooperative owner.

  Its original event token and stack survived adoption and a restored execution

  reproduced the checkpoint digest. Eight Windows native worker tests passed.

- Virtual texture and PCM tests retained active locks across capture/restore,

  reproduced a wrapped PCM unlock, shared untouched pages, and checked the

  sample clock and event ordering over 120 ticks. Speculative texture lifetime

  reuse, sound creation/duplication and shared PCM writes passed. Native fake

  DirectSound Lock/Unlock verified confirmed writes without an audio device.

- Forking an already-open immutable resource reproduced its original handle

  and read cursor after closing and restoring a checkpoint.

- The full online-feature runtime suite passed 246 tests (16 ignored). Final

  Windows host test compilation passed. The additional measured resource test

  used eight 4 MiB textures and eight 512 KiB PCM buffers, a single changed

  4 KiB PCM page per checkpoint, and eight retained frames. Across 120 Debug

  checkpoints, capture p95 was 0.0219 ms and restore p95 was 0.0226 ms. These

  figures measure CPU-side shared media state only. Actual GPU/audio submission,

  live combat and scene loading APS remain unmeasured.

The repeat resource timing measured p95 capture 0.0279 ms and restore 0.0277 ms.

The final paced cooperative regression completed 120 ticks in 1000.769 ms and

1000.689 ms for two and three participants, respectively, replaying three and

five updates with matching states. The normal runtime feature configuration

also passed compilation checks.



## Original synchronized scene tick



- 00439E39 calls the complete physical poll at 004370D0. 00439E3E calls

  the original scene dispatcher; 00439E4E and 00439E57 compare the requested

  and current scene. Only the cooperative source tick replaces the physical

  poll, before the existing scene update consumes its masks. 00437750

  continues to calculate the edges and previous history. The original raw

  keyboard shortcut word 00D7C004 is neutralized; direct text and shortcut

  routing remain separate from the agreed 14 controller bits.

- 0043253A is the reviewed source timer wrapper return. During a source

  tick, the input gate must precede the logic gate and eligible draw gate.

  The original timer poll executes first against the virtual clock.

  The cooperative owner requires exactly one observed logic update before

  retiring its frame. A transition preserves the source draw decision.

- 0043960E requests tavern (4), 00439803 requests Stage Select (6), and

  004398B4 requests gameplay (0). The source audit verifies 64 instruction

  anchors, six scene dispatch entries and six isolated dispatcher cases.

  The dispatcher cases use stubbed timer, update and draw routine replies

  while executing the original scene branching instructions in Unicorn.

- The Start barrier checks the actual initial execution snapshot hash,

  including the virtual kernel's counter frequency/origin, millisecond

  origins, guest timers, RNG and input memory. It rejects mismatched

  starting states. The clock stays constant within each authorized 120 Hz

  tick and advances on completion, independently of the renderer.

- The new source checkpoint is intentionally restricted to reviewed

  interactive scenes. A real scene load can still encounter native message

  handling, resource creation or a resident wait not supported by the

  cooperative owner. No canonical live title clock reset or runnable online

  session was claimed by the isolated tests.



## Experimental Windows Start Game driver and checksum cost



The existing modal Host/Join dialog now uses GameLobby and retains the

transport through a deliberate Start Game action. It exchanges only the

selected character file envelope; the original character loader remains

responsible for loading the virtual slot. The executable SHA-256 is the

connection fingerprint. It does not establish a complete asset manifest

or canonical initial game state.



The native handoff is split into a reversible preflight and a commit.

The original partial title update is finished at the reviewed source tick

checkpoint without advancing the virtual frame. The two/three-peer start

barrier compares the complete execution digest and then acknowledges

native worker transfer on every peer. A mismatch restores the initial

snapshot and releases the parked workers. The runtime also logs short

start digest prefixes for guest/memory/kernel/media to local diagnostics,

without sending or logging guest memory contents.



The source network driver compares GGRS checksums at 120-tick intervals.

The first debug fixture with full resident memory rehashing measured about

63–68 APS including confirmation. Digest caching on immutable 64-page

groups, textures and PCM buffers removed repeated hashing of unchanged

payloads. Changed groups/buffers invalidate their cached digest, while

rollback restores the prior shared immutable group. The repeat local

synthetic source dispatcher fixture completed 120 ticks with matching

final states at 119.68–119.77 APS and zero pending debt, across two and

three participants. These are real loopback TCP/UDP tests with simulated

source scene update bodies, not measurements of the actual game.


## Source calendar at 00434480

The 0.2.831 solo trial reached the real source checkpoint and entered the
120 Hz cooperative driver before rejecting GetLocalTime at 20000470.
The original import at 004344AF writes SYSTEMTIME to 00AF0358; the source
then compares calendar information and copies the sample to 00AF0348.
The cooperative owner obtains the initial local and UTC calendar values
from the host, agrees them over the lobby connection and advances them by
floor(frame * 1000 / 120) milliseconds. Guest SYSTEMTIME encoding and
calendar processing are preserved. Rollback does not query a peer's
current OS clock. Other native calendar/CRT services remain individually
guarded until their contracts are reviewed.

## Source resource path wrapper at 0046C820

The 0.2.833 solo session progressed beyond the calendar service and
failed at PathRenameExtensionA, return 0046C830. The reviewed wrapper
pushes the source path and extension for the SHLWAPI call at 0046C82A.
The original operation modifies its bounded string buffer, not a
filesystem path on disk. The cooperative implementation reproduces
ASCII native extension replacement without querying host state. Native
comparison fixtures include the last dot, backslash and space resets,
forward-slash behavior, empty extensions and MAX_PATH overflow.

Validation: the source import audit passed (76 anchors, 6 transition
cases). The cooperative import/restore regression passed with matching
state hashes, and 14 ASCII fixtures matched the host SHLWAPI behavior.
Non-ASCII paths remain guarded until code-page behavior is supported.
Live gameplay validation remains pending the next developer build.

## Source graphics capability query at 0040E2BE

The 0.2.834 solo session reached the GetCaps virtual call at 0040E2BE
(vtable offset 0x0c, return 0040E2C1). The original caller passes its
stack buffer at ESP+0x88 and checks HRESULT. The rollback owner now
captures the existing modern adapter descriptor per registered device
and writes the same 236 bytes during the query. The descriptor is part
of rollback state and the initial peer-agreement hash. Unknown devices
and mismatched peer descriptors remain guarded. The source audit and
cooperative import/restore regression passed. Live scene progression
requires the next developer trial.

## Source stencil-only clear at 0040F1B0

The 0.2.835 solo trial passed the previous GetCaps blocker. Its generic
confirmation error did not identify the failing command. Source
0040F1CC pushes flag 4 and calls device slot 10 at 0040F1D3; return
0040F1D6 tests the HRESULT and 0040F1D8 stores it. The existing graphics
bridge supplies a D16 depth target without stencil and its modern
renderer returns 8876086C for that clear without modifying the target.
The journal now predicts and confirms that specific result. Other
native failures remain terminal and log their command details.
The actual-import fixture verified matching restored/replayed state
hashes; journal tests verified expected results and non-retry of failed
confirmation. Source audit: 83 anchors, six transition cases.

## Source write-only file wrapper at 004234F0

The 0.2.836 solo trial reached 3001 confirmed ticks (119.97 APS,
zero pending) and then reported CreateFileA at 20000330, return
0042350D. Original 004234FB pushes CREATE_ALWAYS, 00423501 pushes
GENERIC_WRITE and 00423507 calls the native import. The same wrapper
serves several exact save families, so the pathname cannot be inferred
from this return address alone. The online session save owner now
implements the five reviewed write-only families and reads them
back from virtual storage, including guest file handles, offsets,
bounded payloads and deletion/attribute handling for character slots.
The state is included in snapshots and hashes; file contents share
immutable buffers until modified. No host profile writes are issued.
The next trial reports the canonical name of a successfully opened
session writer. Durable progression and ranking read/write remain
separate pending contracts.

## Source offscreen allocation at 00413420

The 0.2.84 solo trial opened chr_data01.sav and progressed to 3001
confirmed ticks at 119.98 APS, before CreateSurface at 21000060,
return 004134C0. Source 00413468 sets flags 7 and 00413491 selects caps 4040 for the video-memory request.
The call at 004134BD uses vtable slot 6; the fallback at 004134EE
selects system-memory caps. The three identified caller sites are
004349BC, 00434C02, and 0046B04E.

The logical offscreen descriptor and COM lifetime are now captured
and hashed. Only confirmed create, clear, copy and release reach
the host; the original offscreen wrapper's video-memory fallback
is resolved within a confirmed command. Modern GPU target removal
preserves queued copies and prevents stale targets when an identity
is reused. The original-import regression and headless Vulkan
copy/release regression passed. The audit verified 95 anchors and
six transition cases. GPU-derived pixels exposed through a guest
read lock still require a deterministic readback contract; actual
native creation in the next live session remains to be validated.

## Online measurement and independent presentation

The old cumulative counter obscured the uneven timing of source
updates. Online pacing records now report net tick completion versus
elapsed wall time once per second, with the original guest logic count,
the QPC timer sample at 0269EAA0, and the configured timer frequency
at 00AE36E0. Short tick intervals are below half the 120 Hz period;
late intervals exceed twice that period. Wall pending is computed
at report time, whereas pacer pending is the last accounted debt.
The applied-confirmed frontier is exclusive; the raw GGRS confirmation
frame is inclusive. Prediction and replay counts refer to executed
updates, while APS uses only newly completed simulation ticks.

The original source dispatcher still advances exactly once per
120 Hz tick. Both modern graphics APIs now copy the completed
confirmed render target into a reusable presentation image. The
host presents that image independently when time is available,
without drawing a new guest frame or invoking the simulation. The
source, unique and repeat presentation rates are distinct measurements.
Snapshots and peer hashes do not include host presentation state.
GPU-cached pixels are not exposed to the speculative guest.
Actual live FPS, 1% lows and gameplay speed require measurement after
the next developer recompilation.

Network records report GGRS RTT and a smoothed successive RTT sample
difference, not direct packet loss or one-way latency. Solo sessions
have no remote endpoint, so ping/jitter are unavailable. The Python
summary preserves these samples and per-peer RTT statistics.

## 0.2.842 evidence and next source pacing contract

The solo session reached Stage 1 Area 1. Its 469 pending ticks and
109.70 session APS were actual CPU/presentation debt, not rollback:
the log recorded zero reexecutions and zero prediction. Full gameplay
windows averaged 103.86 APS and 25.96 presentations/s under the four-tick
catch-up batching. Source simulation alone often exceeded 8.33 ms.
The source draw gate now runs at the original gameplay 60 Hz cadence
on even agreed frame numbers, with logic/input still running at 120
Hz and independently repeated presentation uncapped. Two-tick catch-up
batches retain all debt. The actual speed improvement requires a live test.

The latest multiplayer attempt failed the initial checkpoint barrier.
The previous matched 0.2.841 host/Mambo logs differ in guest/memory/media
while their kernel digest matches. Absolute diagnostic steps, logic
update totals, allocator reuse counts and allocation history are
excluded from the source-specific comparison, while full local snapshot
hashes still include them. Actual allocator structure, memory, guest
registers and media remain compared. The new handshake exchanges
component and bounded region digests to identify the remaining
differences. It does not copy any original resource or guest memory,
and does not authorize mismatched starts.

The source DestroyWindow call at 00439E84 returns at 00439E86 on the
main-loop termination path. The known source request now records a
terminal tick without destroying the native window speculatively.
The terminal flag is restored with snapshots and the host exits only
after confirmation. Source shutdown persistence remains pending.

## 0.2.843 timing evidence

The individual session completed 5,791 ticks in 48.391 seconds, with
zero rollback loads and predicted updates. The source clock reached
2.0419 times wall speed in the tavern while repaying loading debt.
There were 1,738 recovered ticks. The independent Vulkan presentation
rate averaged 1,574.06 calls/s in Immediate mode, while steady-state
gameplay produced 60 distinct source images/s. This confirms two
different rates were being observed.

The next timing contract rebases overdue wall deadlines and runs one
new simulation tick per pump, without skipping agreed frame indices.
Historical rollback reexecution remains separate from live pacing.
Game protocol 000007 enables the source draw at every synchronized tick
instead of fixed gameplay parity. Native presentation is still
independent, with source draws bounded by simulation frequency until
independent scene rendering is implemented.

## 0.2.845 two-instance local start

Both instances reached the start barrier using the same executable on
the same PC. Their kernel, identity, resource-file and character hashes
matched; guest memory, graphics, and audio hashes differed. The title
was still at an independently animated presentation boundary. The
new multiplayer path runs the original title transition to scene 4
before starting GGRS. The machine seeds and neutral input boundary
are shared, and prelude commands commit only after complete agreement.
Released memory and stopped audio cursors are normalized explicitly.
The full comparison is retained; if it still fails, the finer memory
and media diagnostics will locate the remaining divergence.

## 0.2.846 two-instance local start

The tavern prelude now reaches the same scene and duration on both
peers. Graphics agree, while memory and audio remain divergent. One
surviving looping sound has identical PCM but a different native
playback cursor. Its phase is now synchronized at both title transition
boundaries. Reviewed title scroll counters are reset before the prelude.
Protocol 000010 narrows rejected loopback memory checkpoints to 16-byte
spans using bounded digest exchange. The complete checkpoint remains
required; the next real two-instance test must establish agreement.

## 0.2.847 two-instance local start

The audio checkpoint now agrees after the title loop phase fix. Only
source guest/memory hashes differ. The 18-page, 40-span diagnostic
pointed to independent renderer histories, local timestamps, message
scratch data and mouse event state. Normalize the reviewed fields at
multiplayer entry using the agreed clock and neutral input boundary.
Protocol 000011 additionally identifies differing four-byte words.
The complete state comparison remains mandatory; unknown heap and
other source values require further evidence before adjustment.

## 0.2.848 two-instance local start

The two peers still agree on graphics, audio, kernel, files, identities
and characters. Memory divergence dropped to five groups / six pages /
17 spans. Four-byte differences identify stale local physical-controller
histories, opening countdown, window coordinates, QPC timer origins and
UTC cache fields. Reset the reviewed state at multiplayer entry using
the original initialization semantics and host clock. Protocol 000012
adds the agreed CRT daylight status and scoped timezone replay contract.
The remaining six heap words cannot yet be attributed to a source object;
local allocation ownership and candidate reference diagnostics have been
added. The full checkpoint remains mandatory.

## 0.2.849 two-instance local start

Previously differing controller history, opening, window, timer and UTC
fields now agree. Remaining variation is concentrated in heap data and
one title background scratch word. Allocation ownership identifies the
keyboard state buffer and mouse wrapper; clear these physical samples
before synchronized polling. Clear released storage before the title
prelude and alignment padding before/after it, preserving all requested
live bytes. Clear the retired title filename at scene 4. Protocol 000013
adds separate CPU/allocator digests for diagnosis while retaining the
full state comparison. Actual gameplay agreement is pending.

## First real tavern sessions

The corrected start checkpoint succeeded in the three most recent logs
labeled 0.2.849. The first Online run reached 3,568 ticks before the
preselected-character guard rejected the original stage transition.
Connected peers can now remain inactive. The protocol 000014 lobby
agrees on a voluntary shared character catalog of up to fifteen records,
with the original tavern handling selection or creation. Local saves
remain isolated. Stable in-combat rollback and performance are pending
real gameplay validation.


## Owner-specific local characters and confirmed persistence (protocol 000015)

The shared fifteen-record catalog is superseded. Each participant receives a
separate fifteen-slot namespace, with source slot numbers retained in the
original tavern and a virtual filename range of 01–45 inside rollback I/O.
Two participants may independently use local slot 15. The verified source
formatting seams are 0044E980 (loader), 0044EB2C (writer), and 0044EBDB
(deletion). Generated source prologue fixtures confirmed the exact caller
stack layout at each seam. Only the 00405AC7 conflict comparison changes during
an owner-namespaced online tick. The original selection, file encoding,
world simulation and 120 Hz clock remain in place.

Successful source writes are snapshotted, replayable and delivered to the
local owner's existing character profile only after confirmation. A confirmed
write carries the preceding decoded record hash, so an unexpected local edit
is preserved by using another free slot or a recovery file. Online deletion
remains session-local. Independent additional local profiles persist across
restarts for same-PC testing. Automated transport, source frame, rollback,
profile reopen and package fixture checks passed. Live game validation with
2–3 people and actual progression remains pending a user-generated build.

## 0.2.855 local two-instance start regression

Both instances completed lobby setup. The owner catalog was empty on both,
and all checkpoint components except guest memory agreed. The detailed
comparison found a single differing word at 00808CC0. The reviewed source
routine 0040D320 XORs this word with 1 when finishing the vertex element
array. Clear this local presentation parity at the shared title epoch.
The full checkpoint comparison remains enabled. Live two-client verification
and subsequent character selection are pending the user's test.

## 0.2.856 character visibility rollback

The successful two-instance start exposed an empty catalog caused by the
unchecked import option. The local four saves were intact. The experimental
owner-catalog exchange is removed from live sessions in protocol 000016.
Local character files retain their original slot numbers and paths. Only
their digest is compared across participants. Different catalogs cannot
start a deterministic multiplayer simulation until independent selection
is designed; this is a temporary restriction for connection testing.

## Independent P2P character slots (protocol 000017)

Replace identical-catalog preflight with the automatic owner-scoped
catalog exchange. Each peer has exactly fifteen original local slots
and up to thirty temporary remote slots. The host relays bounded
records over the existing TCP lobby and the combined catalog digest
is checked before native handoff. Local input is mapped to the
agreed owner, not to the host's profile. The original loader/writer
formatter resolves that owner's numbered file. The reviewed 00405C2E
comparison also skips cross-owner refresh when their local slot
numbers match. Source SystemData is synchronized into guest memory
with host system words and owner-specific default cursor indices.
Only confirmed owner save effects leave the session. Actual cross-PC
gameplay and profile acceptance remain pending.

## 0.2.86 cross-computer start

The host and Mambo reached the source start barrier with the same four-plus-two
character catalogs, allocator, CPU, graphics, audio, files and clock. Only four
guest memory groups differed: 0047D000, 009FD000, 0267D000 and 30000000.
The remote report did not identify individual words. Read-only source analysis
identified additional retired intro, local presentation timestamp, QPC scratch,
auxiliary elapsed-clock and physical input acquisition state within these
groups. Normalize those reviewed fields at multiplayer entry. Protocol 000018
allows bounded page/span digest comparison across machines with local-only
word digest logs. A non-loopback synthetic disagreement test confirmed the
diagnostics and continued rejection of unequal states. The actual remaining
word differences are unverified until the next cross-PC test.
