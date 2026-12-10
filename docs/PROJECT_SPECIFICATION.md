# RBO Native — Project Specification

- Document ID: RBN-SPEC-001
- Version: 0.3.0 (document version, not product release)
- Status: User-approved static-recompilation direction; implementation experimental
- Date: 2026-11-22

The detailed approved decisions are recorded in
[ADR-0002](architecture/decisions/ADR-0002-static-recompilation.md).
The user directs the project, performs gameplay/configuration tests and provides feedback.

## 1. Purpose

Create tools that statically translate the logic of an identified user-owned RBO
executable and build a separate native executable, with a modern platform layer.
The original executable is build input, never the runtime process. Preserve original
gameplay and menus, subject to progressive verification. Native glitches are evaluated
individually from v0.5.0; reproducing all glitches is not required. The current
product scope is defined in [PROJECT_VISION.md](PROJECT_VISION.md).

The project targets the base game and all known expansions. Actual support is evidence-based and will be declared per feature, release, and platform.

## 2. Approved project decisions

| Item | Decision |
|---|---|
| Repository | `RBO-Native` |
| Hosting | GitHub |
| Initial visibility | Local preparation for a private GitHub repository; remote creation requires explicit approval |
| Intended public visibility | Public after review |
| Intended source license | MIT |
| Primary language | Rust tools/runtime and current Rust AOT generation, under experimental ADR-0003 |
| Build system | Cargo with pinned toolchain and lockfile; legacy CMake scaffold retained as historical |
| Target platforms | Windows x86-64; Windows 11 is the primary test environment |
| Target architectures | x86-64 first; original code is x86 PE32 |
| Scope | Base game and all expansions |
| Game data distribution | Prohibited by project policy |
| Development assistant | ChatGPT; DeepSeek is not part of the workflow |

## 3. Product objectives

- Run supported RBO installations through a native implementation.
- Read supported game data from a directory selected by the user.
- Preserve original behavior through translated logic and documented, testable platform replacements.
- Preserve the distinction between game data and project code.
- Provide reproducible builds and automated tests.
- Make platform-specific behavior replaceable and isolated.
- Provide clear compatibility information and known limitations.

## 4. Non-objectives

- Shipping the original game or any expansion.
- Shipping original game assets, sounds, music, fonts, scripts, executables, or libraries.
- Requiring the original executable to run in the background.
- Guaranteeing compatibility before testing.
- Circumventing technical protection measures or license restrictions.
- Representing the project as official or endorsed by the rights holders.

## 5. User and runtime model

1. The user obtains and maintains their own game installation.
2. The user explicitly selects its local directory in RBO Native.
3. Discovery identifies executable/data profiles by hash and reports unsupported copies.
4. Preparation generates a separate local build without changing the original directory.
5. The launcher configures resolution/controls and starts the newly built executable.
6. Unsupported, missing, or ambiguous data is reported clearly.
7. Runtime operation remains local; no game data is uploaded by default.

No game files or generated game-derived code/binaries are to be included in source
control, CI artifacts, release packages, issue attachments, or documentation examples.

## 6. Functional areas

The following are planned domains, not claims of completed implementation:

- Application lifecycle and configuration
- Platform abstraction
- Asset discovery, cataloguing, and decoding
- Graphics and 2D rendering
- Animation and sprite playback
- Audio playback and mixing
- Input mapping and controller support
- Timing, collision, and physics behavior
- Gameplay state and combat
- Character, enemy, boss, and stage logic
- Menus, HUD, and localization
- Save data and progression
- Three local players with keyboard/controller combinations and pause on controller disconnect
- Expansion and version detection

## 7. Quality attributes

- Portability: avoid OS-specific assumptions in core modules.
- Reproducibility: documented build requirements and deterministic tests where practical.
- Maintainability: small modules, explicit interfaces, and architecture decision records.
- Observability: structured logs and actionable error messages.
- Performance: profile before optimizing; establish measurable budgets later.
- Security: treat user-supplied files as untrusted input and validate lengths, offsets, and decompression limits.
- Compatibility: document tested game versions, expansions, features, and platforms separately.

## 8. Technical baseline

Rust/Cargo is the current experimental baseline; Rust 1.100.0 is pinned for the
first experiment. `unsafe` may be used where justified and documented. The current
own inspector/scalar translator uses safe Rust. iced-x86 decodes instructions;
object reads PE metadata. Neither is a complete RBO recompiler. Dependencies are
fixed in Cargo.lock and documented in THIRD_PARTY_NOTICES.md. SDL3 remains a
candidate; no rendering or audio backend is adopted. C++/CMake is a legacy scaffold.

Avoid locking the project into a rendering or audio architecture before format and behavior research provides evidence.

## 9. Evidence and compatibility levels

Every reverse-engineering note and feature should use one of these labels:

- **Observed:** directly observed in a user-provided installation or controlled run.
- **Confirmed:** independently reproduced and supported by tests or multiple observations.
- **Hypothesis:** plausible interpretation requiring validation.
- **Unknown:** insufficient evidence.
- **Implemented:** code exists, but this alone does not imply correctness.
- **Verified:** implementation passes defined tests against documented reference behavior.

A compatibility claim must identify the game version/expansion, platform, test method, and result.

## 10. Milestones

The current operational breakdown, acceptance checkpoints and provisional weighted
progress are maintained in [Project phases](development/PROJECT_PHASES.md) and
`docs/development/PROJECT_PROGRESS.json`. F0–F8 refine the high-level milestones
below. Current planning estimate: 32%; verified playable progress: 0%.

### M0 — Repository foundation
- Establish repository structure, policy, build, CI, and documentation.
- No game compatibility claims.

### M1 — Installation and format inventory
- Define a safe user-supplied installation workflow.
- Catalogue file types, signatures, sizes, and relationships without publishing copyrighted contents.
- Create synthetic test fixtures.

### M2 — Format specifications and tooling
- Document confirmed formats and unknowns.
- Build local inspection and validation tools.
- Add parser tests and malformed-input tests.
- Establish a reproducible static-translation experiment using an identified base executable.

### M3 — Runtime foundation
- Establish platform, timing, logging, input, and asset interfaces.
- Introduce graphics and audio backends based on evidence.

### M4 — Vertical slice
- Reach the original startup/title sequence through the newly built executable,
  without the old update notice; then implement a small playable path.
- Compare behavior against the reference installation.

### M5 — Base-game coverage
- Expand systems and regression coverage.

### M6 — Expansion coverage
- Add each expansion as a separately tracked compatibility target.

### M7 — Portability and release
- Validate Windows first; evaluate Linux and ARM64 later.
- Publish compatibility matrix, reproducible builds, and reviewed release artifacts.

## 11. Acceptance criteria for the first foundation release

- A locked Cargo build and synthetic tests succeed on the configured runner.
- The inspector identifies the base reference and a generated scalar probe compiles/runs locally.
- These are tool-foundation criteria, not the product's game-start acceptance criteria.
- No original RBO content is tracked.
- License and third-party dependency records are present.
- Documentation distinguishes plans from implemented features.
- Tests run in CI.
- No unsupported compatibility claims appear in README or release notes.


## 12. Historical delivery priority — 2026-11-17 (revised below)

User decision: F5 prioritizes a usable playable build over 100% precision at that
stage. Include configurable controls/resolution and functional selection between
Base and Base+Ex1/Ex2/Ex3; bring forward the necessary F6/F7 integration. Complete
coverage and robustness remain tracked separately. After obtaining that build,
collect local logs and gameplay video with game audio to compare fidelity and
investigate differences. Strict fidelity acceptance remains in F8/1.0.0; the
faithful-gameplay objective remains. The subsequent 2026-11-22 decision supersedes
the requirement to preserve every native glitch and the expansion requirement for
the first playable delivery.
See development/PROJECT_PHASES.md and F5_PLAYABLE_VALIDATION.md for acceptance
and evidence requirements. No implemented feature or additional progress is
claimed by changing delivery order.


## 13. Approved vision update — 2026-11-22

[PROJECT_VISION.md](PROJECT_VISION.md) is the current product vision. v0.5.0 is a
playable base-game section; v0.7.0 an alpha/beta with all base characters, stages,
bosses and endings accessible; v1.0.0 the complete base and Ex1/Ex2/Ex3 with
functional fidelity. Versions are not completion percentages.

Native Japanese plus editable/importable/exportable dialogue/translation support
is required for 1.0.0; no additional complete translation is mandatory. Cosmetic
mods by category are desirable, conditional on game functionality and deferrable;
they must not change code, hitboxes, damage, stats, physics, AI or core rules.
Use the original font first; evaluate replacements only if required characters
are missing. Windowed, exclusive Fullscreen and Borderless Fullscreen are targets.
In-game controls/audio/graphics settings are desirable, not mandatory for 1.0.0.

The user may authorize a public repository around 0.7.0 for cross-hardware testing.
No publication or automatic log upload is authorized by this planning decision.
