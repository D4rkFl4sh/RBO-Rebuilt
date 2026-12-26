# Development Status

Evaluated on 2026-12-25 for Windows x86-64, base game and Ex1 through Ex3.

**Overall progress is 67.9%.**
This measures weighted deliverables and their evidence. It does not estimate remaining time, code coverage or playability on every PC.

## Scoring

Each checkpoint totals 100% in internal weights. A subgoal earns its weight multiplied by its current state score.
Checkpoint progress is that sum divided by 100. The overall score is the sum of global weight times checkpoint progress divided by 100.
Category progress is the weighted sum of its checkpoints divided by the category share. The generator rounds only displayed values.

| State | Score | Meaning |
| --- | ---: | --- |
| Not Started | 0% | No implementation or accepted execution evidence. |
| In Development | 25% | An implementation is incomplete or the workflow still has blocking gaps. |
| Implemented | 60% | The path exists and can be reviewed or checked in isolation. |
| Partially Verified | 80% | There is execution evidence, with acceptance gaps stated below. |
| Verified | 100% | The stated subgoal has met its scoped acceptance criteria. |

## Categories

| Area | Share | Milestones | Progress |
| --- | ---: | --- | ---: |
| Core & Base Game | 39% | C01, C02, C03, C07, C08 | 85.4% |
| Graphics, Display & Audio | 17% | C04, C05, C06 | 74.6% |
| Launcher & Distribution | 13% | C09, C10 | 81.6% |
| Performance & Stability | 17% | C11, C14 | 63.5% |
| Expansions | 14% | C12, C13 | 3.2% |

## C01 — Foundation & Architecture

Global share 5%. Current progress 96.0%.

| Acceptance criterion | Internal weight | State | Evidence and remaining gaps |
| --- | ---: | --- | --- |
| Modular Rust workspace and architecture decisions | 30% | Verified | Cargo workspace and ADR-0002. |
| Read-only source policy and local translation | 30% | Verified | Original image checks and separate build outputs are in use. |
| Reproducible regression checks | 20% | Verified | Runtime, translator and numeric test suites exist and have run. |
| Documentation and maintenance support | 20% | Partially Verified | Current audit and tool tests exist. Routine storage management remains incomplete. |

## C02 — Static Recompilation & Runtime

Global share 12%. Current progress 85.0%.

| Acceptance criterion | Internal weight | State | Evidence and remaining gaps |
| --- | ---: | --- | --- |
| Translated startup, CPU and memory foundations | 25% | Verified | Base runtime reaches title and gameplay from locally generated code. |
| Instruction, service and runtime coverage | 45% | Partially Verified | Base longplay reached credits. Some callbacks, services and dispatch paths remain under validation. |
| End-to-end execution coverage | 30% | Partially Verified | Release-independent Windows base execution is demonstrated. Alternate paths and unsupported entries remain. |

## C03 — Base Game Functionality

Global share 12%. Current progress 94.0%.

| Acceptance criterion | Internal weight | State | Evidence and remaining gaps |
| --- | ---: | --- | --- |
| Title, tavern, character selection and stage entry | 20% | Verified | Repeated manual runs through these scenes. |
| Base campaign can reach credits | 50% | Verified | User completed the base game through Stage 8. |
| All classes, mechanics, encounters and optional routes | 30% | Partially Verified | Combat and transitions have broad coverage. Full class, skill and scene coverage remains open. |

## C04 — Graphics APIs & Rendering

Global share 8%. Current progress 68.0%.

| Acceptance criterion | Internal weight | State | Evidence and remaining gaps |
| --- | ---: | --- | --- |
| Vulkan rendering and compatibility | 35% | Partially Verified | Developer and laptop logs exist. Intel artifacts and widescreen edge defects remain. |
| Direct3D 11 rendering and compatibility | 30% | Partially Verified | Notebook and desktop gameplay logs. Driver and fidelity coverage remains incomplete. |
| Direct3D 9 legacy compatibility | 20% | Partially Verified | Windowed 4:3 backend exists. Full-run validation remains open. |
| OpenGL support | 15% | Not Started | No OpenGL backend has been established. |

## C05 — Display & Modern Presentation

Global share 5%. Current progress 92.0%.

| Acceptance criterion | Internal weight | State | Evidence and remaining gaps |
| --- | ---: | --- | --- |
| Classic aspect and window modes | 30% | Verified | User validated 4:3 quality, fullscreen, borderless and minimize. |
| Native widescreen and fidelity | 40% | Partially Verified | Longplays confirm 16:9 gameplay. Some stage edges and effects still need review. |
| Live resize and aspect fit | 30% | Verified | The maintainer validated window resizing and Keep Aspect Ratio. |

## C06 — Audio & Multimedia

Global share 4%. Current progress 66.3%.

| Acceptance criterion | Internal weight | State | Evidence and remaining gaps |
| --- | ---: | --- | --- |
| Music and sound effects during gameplay and focus changes | 45% | Partially Verified | User validated pause with audio. Broader transitions and backend tests remain. |
| Opening and credits media | 30% | Partially Verified | Opening playback is available. Credits artwork coverage needs comparison. |
| Independent audio mix controls | 25% | In Development | Master volume is implemented. Separate music and SFX controls are planned. |

## C07 — Input & Local Multiplayer

Global share 5%. Current progress 80.0%.

| Acceptance criterion | Internal weight | State | Evidence and remaining gaps |
| --- | ---: | --- | --- |
| P1 capture, defaults and persistence | 45% | Partially Verified | Capture is in use. The new arrow/Z/X/C/V mapping and reset need in-game validation. |
| Independent P2/P3 device and control assignment | 25% | Partially Verified | The launcher supports separate control bindings for all three players. The maintainer validated a PS4 controller in v0.2.523. Broader device coverage remains open. |
| Local play and campaign coverage for three players | 30% | Partially Verified | The maintainer validated local play with three players on one PC. A complete three-player campaign run has not been recorded. |

## C08 — Persistence, Rankings & Replays

Global share 5%. Current progress 60.8%.

| Acceptance criterion | Internal weight | State | Evidence and remaining gaps |
| --- | ---: | --- | --- |
| Characters and save persistence | 35% | Partially Verified | Characters persist through development sessions. Deletion and migration need full checks. |
| View Ranking, Character Stats and Best Times | 35% | In Development | Ranking files and persistence paths exist. Best Times and full menu validation remain open. |
| Replay recording and playback | 30% | Partially Verified | The maintainer confirmed that replays work. Coverage across game modes and longer sessions remains open. |

## C09 — Launcher, Builder & Updates

Global share 8%. Current progress 87.0%.

| Acceptance criterion | Internal weight | State | Evidence and remaining gaps |
| --- | ---: | --- | --- |
| Launcher, API selection and build workflow | 35% | Verified | Used in repeated developer and portable sessions. |
| Public update checks and legacy tester migrations | 40% | Partially Verified | The public launcher checks GitHub Releases. Legacy tester launcher migration and installation of updates across different setups still need validation. |
| Unified distribution-facing workflow and settings | 25% | Partially Verified | The unified launcher compiles the game, provides settings, and can start the installed game. Recompilation succeeded in a tester run, and the Build-to-Play fix passed a simulated completion check. |

## C10 — Distribution & Build Management

Global share 5%. Current progress 73.0%.

| Acceptance criterion | Internal weight | State | Evidence and remaining gaps |
| --- | ---: | --- | --- |
| Portable packaging and user-data isolation | 35% | Partially Verified | Portable users have provided logs. Fresh-build control defaults and clean installs need validation. |
| Local artifact retention and rollback | 35% | Implemented | Development selector, integrity checks and synthetic retention tests. Live restoration and portable rollback remain unverified. |
| Release packaging and publication readiness | 30% | Partially Verified | The v0.2.9 Windows installer is publicly available on GitHub Releases. A standalone installer completed local recompilation, and clean-machine and repeat-install coverage remain open. |

## C11 — Performance & Optimization

Global share 10%. Current progress 63.5%.

| Acceptance criterion | Internal weight | State | Evidence and remaining gaps |
| --- | ---: | --- | --- |
| Repeatable FPS/APS and low-percentile metrics | 35% | Partially Verified | Desktop, laptop and tester logs include per-area summaries. |
| CPU hot paths and load optimizations | 35% | Partially Verified | FOB, lists, x87 and resource startup changes exist. A/B evidence across hardware remains limited. |
| Meet timing goals on representative hardware | 30% | In Development | Laptop Stage 6 Area 4 showed 84.42 mean APS and 13.24 APS 1% low in v0.2.31. |

## C12 — Expansion Integration

Global share 6%. Current progress 7.5%.

| Acceptance criterion | Internal weight | State | Evidence and remaining gaps |
| --- | ---: | --- | --- |
| Identify compatible expansion inputs | 30% | In Development | Packed-resource handling and source policies exist for base. Ex1/Ex2/Ex3 identities and runtime profiles need work. |
| Generate and start Ex1, Ex2 and Ex3 builds | 45% | Not Started | No demonstrated expansion build or launch. |
| Expansion selection in Builder and launcher | 25% | Not Started | No validated selection or installation flow. |

## C13 — Expansion Functionality

Global share 8%. Current progress 0.0%.

| Acceptance criterion | Internal weight | State | Evidence and remaining gaps |
| --- | ---: | --- | --- |
| Ex1 gameplay and completion | 30% | Not Started | No accepted playthrough. |
| Ex2 gameplay and completion | 30% | Not Started | No accepted playthrough. |
| Ex3 gameplay and completion | 30% | Not Started | No accepted playthrough. |
| Expansion persistence and base regression | 10% | Not Started | No accepted cross-expansion validation. |

## C14 — Stability & Fidelity

Global share 7%. Current progress 63.5%.

| Acceptance criterion | Internal weight | State | Evidence and remaining gaps |
| --- | ---: | --- | --- |
| Representative base playthroughs and crash recovery | 35% | Partially Verified | Base reaches credits. Tester retests and focus/power scenarios remain. |
| Behavioral and audiovisual fidelity | 35% | Partially Verified | Original camera and timing are used as references. Known visual defects remain. |
| Hardware matrix and repeatable regression acceptance | 30% | In Development | Multiple tester systems contribute logs. Full backend, input and longplay coverage remains open. |

## Scope and evidence

- Local architecture and source policy are recorded in the [specification](../PROJECT_SPECIFICATION.md).
- Manual and automated findings are recorded in the [development changelog](CHANGELOG.md) and the [compatibility matrix](../compatibility/COMPATIBILITY_MATRIX.md). Raw tester logs remain private.
- Linux, ARM64, localization tools, cosmetic modding, online multiplayer, P2P, rollback netcode and online lobbies are outside this score.
- The 40% F0–F8 result is preserved in the [historical phases](PROJECT_PHASES.md). Its scope and scoring differ from the current model.
- [PROJECT_PROGRESS.json](PROJECT_PROGRESS.json) contains the assessment. Run `python scripts/generate_development_status.py --check` to confirm derived files match.
