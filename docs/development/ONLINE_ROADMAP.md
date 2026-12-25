# RBO-Rebuilt — Online multiplayer roadmap

The title's experimental Settings row becomes Online. Preserve the original
offline menu, the local three-player rules, character selection, progression,
and save behavior. The Online page now offers Host Game, Join Game and Back to Title. Host/Join
open an experimental direct-IP connection test; live gameplay remains gated.

## First implementation

1. Audit the original tavern flow, three-player input assignment, character
   selection, stage eligibility, save ownership, and scene transitions.
2. Design a host-mediated P2P session for two or three players with direct
   IP and port entry, Host Game, Join Game, connection state and version checks.
3. Audit determinism over the original guest state, timers, RNG, input sampling,
   file I/O and asynchronous host services. Establish a repeatable state hash.
4. Design snapshots and restoration of simulation state, including safe
   suppression of repeated audio, rendering and persistence during reexecution.
5. Compare rollback libraries against the existing Rust runtime and the 120 APS
   simulation budget before selecting an implementation.
6. Adapt the tavern to remote player slots and local character ownership.
   Validate synchronized selection, stage transitions and final progression.
7. Measure connection latency, jitter, packet loss, rollback depth, memory and
   reexecution cost. Verify two- and three-player gameplay and offline regression.

Build History / Rollback is an independent developer feature. It must retain
compatibility with previous RBO-Native builds.

The roadmap records planned functionality. The maintainer has validated remote connectivity. Live network gameplay and rollback acceptance remain pending. No new release version is assigned.

## Current evidence

The static and bounded emulation findings are recorded in
[ONLINE_CORE_AUDIT.md](ONLINE_CORE_AUDIT.md). ON01 and ON02 are partially
verified against the reviewed base revision. ON03 verifies the reviewed RNG
paths and an isolated equal-input Rust fixture; live gameplay determinism is
still pending. ON04 has incremental capture and restoration with shared 4 KiB pages for
import-free fixtures. Synthetic benchmarks and retained-history tests passed;
live snapshot boundaries, history budgets and rollback timing remain pending.
ON05 selects GGRS and connects ordered rollback requests to shared snapshots
using an optional isolated Rust runtime feature. Two- and three-player sync
tests and a three-peer delayed-input test passed. ON06 adds the agreed
participant roster, original input and join-poll adapter, and collision-free
character identity/confirmation plan. Two- and three-slot isolated tests
and original bounded probes passed. Live character exchange, persistence,
networking and game service contracts remain pending. ON07 adds an isolated
120 Hz session pacer with retained debt and measured latency/loss profiles.
Eleven timed two/three-peer fixture cases completed all ticks and matched
their reference state hashes. Higher delay profiles reduce replay spikes;
heavy-load maximum rollback time can still exceed the tick budget.
The direct-IP title integration now verifies a real local TCP/UDP probe with
two and three participants, each advancing 600 synthetic ticks at 120 APS.
LAN/VPN peer acceptance, visual menu acceptance and real gameplay remain
outstanding.

## Online pause behavior

- Pressing Pause online opens that participant's menu while the shared
  simulation, opponents and other players continue at the session tick rate.
- The offline pause mechanic remains intact. Focus loss and the online menu
  must not freeze the shared online clock.
- The pause menu is local presentation state and must not be included in the
  deterministic simulation hash. Menu input routing needs its own acceptance
  test so it cannot accidentally freeze other participants or alter their input.
- A session must remain synchronized with two or three players while one
  participant opens, navigates and closes the menu.

## Cooperative live-state foundation (December 19)

The maintainer confirmed remote Host/Join connectivity. The current connection
probe still ends after its synthetic ticks. There is no live Start Game action.
The cooperative checkpoint owner now includes guest worker contexts and
mappings, logical synchronization and virtual time, and immutable file handle
state. The GGRS pacer drives this owner in tested two/three-player fixtures at
120 Hz with recovered input and matching final states. The actual running
native process, graphics, audio and mutable saves still require an ownership
and confirmed-effects bridge before live multiplayer can be enabled. See the
December 19 measurements and outstanding contracts in ONLINE_CORE_AUDIT.md.

## Synchronized game lobby and media stream (December 19)

A dedicated protocol now retains the live connection through content agreement,
title readiness, selected-character exchange and synchronization of the
cooperative GGRS session. Session character files are validated and offered
through the original read-only filename namespace. A lobby authorization can
resume the original Start Game branch without a synthetic scene transition.
Confirmed-only graphics and audio-control commands for established objects now
have a Windows native submission adapter, including copied per-draw visual
metadata and rollback-safe one-time delivery. Actual native resource lifetime,
streaming audio, live source tick and message integration, confirmed save
routing and semantic character checks remain pending. A playable Start Game in
the Online UI is therefore still awaiting the live ownership handoff.

## Mutable media and native worker transfer

The cooperative owner now restores virtual texture/PCM locks, shared media
contents, PCM sample timing, notification state, resource lifetimes and the
original COM identity allocation order. An explicit Windows worker park/commit
handoff preserves pending waits, contexts, TEBs, stacks, event tokens and open
immutable resource cursors. It has passed a native worker transfer fixture.
The native confirmed-media sink supports Vulkan texture and DirectSound PCM
updates and lifetime commands. The source Start Game branch remains prepared
behind the synchronized lobby permit. Live native driver adoption, source
message/input and scene tick integration, canonical timer/RNG state and actual
gameplay verification remain pending. See ONLINE_CORE_AUDIT.md for timings.

## Original input, timer and scene checkpoint

The prepared source execution path uses the main-loop boundary 00439E39,
immediately before the original physical input poll and scene dispatcher.
A cooperative GGRS frame supplies the ordered three-slot masks (unused slots
are neutral); the original edge/history routine stays in charge of button
presses and releases. The source timer wrapper grants one input and logic
gate per frame while the virtual clocks use the shared 120 Hz timeline.
The GGRS start barrier compares the execution snapshot, including clock
origins, guest timers and input memory, and rejects different starting states.

The original dispatcher was exercised in isolation for title to tavern,
tavern to stage select, stage select to gameplay, and three stay-in-scene
cases. The cooperative source tick refuses incomplete or unreviewed scene
boundaries. This is preparation for the live driver: native title adoption
must establish equivalent timer/RNG state on every peer, reach the reviewed
checkpoint, exchange characters, and route actual devices and window events.
Start Game is still awaiting this live connection and end-to-end validation.

## Experimental real-game Start Game entry

Host Game and Join Game now open the real session lobby instead of running
the 600-tick connection probe. A participant selects an existing local
character save slot and exchanges its validated file envelope through the
lobby. The dialog retains TCP/UDP and enables Start Game only for the host
once the roster has agreed. Guests display their virtual character slot
and wait for the host's command before automatically entering preflight.

The Windows owner prepares a native worker/media/file handoff and captures
a reversible baseline. It completes the reviewed original title Start Game
branch, reaches 00439E39 without consuming a network frame, and compares
the actual cooperative checkpoint over TCP. The host supplies a common
virtual clock origin. The native workers are committed only after the
checkpoint agrees and all participants acknowledge ownership transfer.
The online loop then drives the real translated source at 120 Hz with
GGRS inputs, confirmed-only media and periodic desynchronization checks.
Windows messages are kept outside the shared guest while online, and
launcher-mapped controller input is sampled from the configured first
player's DirectInput keyboard plus existing pad mapping.

This is a connected experimental entry path, with real-game compatibility
still unverified. Independent live title instances have not yet been
shown to produce identical memory, timer/RNG, CPU, worker and resource
state. A disagreement restores the parked title baseline before committing
native workers. Direct legacy joystick bindings, text input, local online
pause presentation, unsupported native services, save confirmation and
the full native scene load sequence remain to be verified or adapted.
The first gameplay trial must use an already supported Vulkan configuration.

### Solo rollback pilot

Host Game accepts one participant for local testing. The solo lobby binds
only an ephemeral loopback UDP socket; no external listening port or
second device is required. It retains the same original title handoff,
character namespace, GGRS session, source checkpoints, 120 Hz pacer and
confirmed native media pathway. Unused guest player slots remain neutral.
There are no remote inputs to predict or cross-peer checksums to compare
in this mode. Real-game compatibility is still subject to gameplay tests.
