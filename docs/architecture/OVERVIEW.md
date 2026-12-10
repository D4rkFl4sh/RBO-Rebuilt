# Architecture Overview

Current direction: [ADR-0002](decisions/ADR-0002-static-recompilation.md).
The module map below is conceptual; it is not evidence that those runtime modules exist.
Current Rust code is in `crates/rbo-recomp/`. `src/` and CMake remain the legacy scaffold.

## Architectural boundaries

RBO Native is divided into four major boundaries:

1. **Application shell (`app`)** — startup, shutdown, configuration, command-line options, and orchestration.
2. **Translated game logic and modern services** — original behavior translated in a local build; platform services implemented separately in Rust or experimentally selected components.
3. **Platform layer (`platform`)** — operating-system integration, filesystem paths, timing, windowing, and platform-specific services.
4. **User data boundary (`assets`)** — discovery, validation, decoding, and caching of files supplied by the user.

Build preparation requires an identified user-provided executable and data.
The generated runtime must not launch the original executable or interpret its x86 code.
Generated game-derived source/binaries stay local and outside repository contents.

## Dependency direction

- `app` may depend on engine interfaces and platform composition.
- Engine modules may depend on stable core abstractions.
- Platform implementations satisfy interfaces defined by portable modules.
- Asset readers expose validated data to consumers; they do not own gameplay rules.
- Tools may reuse parsers and validators but must not embed game content.

Avoid cyclic dependencies. Introduce interfaces only where there is a real portability or testing need.

## Initial module responsibilities

| Module | Responsibility |
|---|---|
| `core` | Common types, logging, errors, clocks, configuration |
| `platform` | OS services and platform adapters |
| `assets` | User installation discovery, file validation, format readers |
| `graphics` | Renderer abstraction, textures, sprites, animation |
| `audio` | Audio device, decoding interfaces, mixing, playback |
| `input` | Keyboard, mouse, controller, action mapping |
| `physics` | Timing, collision primitives, movement behavior |
| `gameplay` | Game states, combat, entities, progression |
| `ui` | Menus, HUD, layout, text presentation |
| `tools` | Local inspection and validation utilities |

## Data safety

All user-supplied files are untrusted input. Parsers must validate bounds, integer overflow, offsets, lengths, recursion depth, and decompression sizes. Prefer read-only access to the source installation. Any derived cache must be local, documented, and safely disposable.

## Rendering and audio decisions

No final backend decision is made in this document. SDL3 is a candidate for platform services. Rendering and audio interfaces must be selected after the team understands the game's requirements and validates dependency licenses.

## Architecture decision records

Significant decisions belong in `docs/architecture/decisions/` using numbered ADR files. Each ADR should record context, decision, alternatives, consequences, and status.
