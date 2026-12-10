# RBO-Native

An unofficial, non-commercial fan project that builds a native runtime for a
user-provided copy of Ragnarok Battle Offline. The project uses static
recompilation and Rust host services. Its current target is **Windows x86-64**,
with Windows 11 as the primary test environment.

RBO-Native is independent of Gravity and the game's original developers or
publishers. The game's names, trademarks, artwork, audio, and data belong to
their respective owners. The MIT license is intended for the project's own
redistributable code. Copyright (c) 2026 D4rkFl4sh.

## Status

| Scope | Progress | Evidence |
| --- | --- | --- |
| Formal development checkpoints | `████░░░░░░` 40 / 100 | Published local checkpoint weights from December 1, 2026. |
| Base game | Tested through the credits | A maintainer playthrough completed the base game. Individual mechanics, replay behavior, and rendering still require validation. |
| Expansions | Pending validation | Compatibility is tracked independently from the base game. |
| Distribution | Local preparation | The source repository is being prepared for private GitHub use. |

The checkpoint score describes accepted deliverables. See the
[phase plan](docs/development/PROJECT_PHASES.md),
[checkpoint data](docs/development/PROJECT_PROGRESS.json), and
[development log](docs/development/CHANGELOG.md).

## Goals

- Preserve original gameplay, controls, and pacing while replacing Windows host services.
- Improve frame pacing and loading times, with comparisons using real gameplay logs.
- Validate the base game's features before expanding compatibility testing.
- Keep builds reproducible from a user's local copy. Provide a separate path for tester updates after approval.
- Qualify the v0.5.0 milestone only after base-game functionality, performance work, and most visual fixes meet the project's acceptance criteria.

## Windows development

1. Use the Rust toolchain pinned in [rust-toolchain.toml](rust-toolchain.toml) and the Windows x86-64 MSVC build tools.
2. Run `cargo test --workspace --locked` and `python -m unittest discover -s tests/unit -p "test_*.py"` for synthetic checks.
3. For a gameplay build, follow the [local launcher and Builder guide](docs/development/LAUNCHER.md) with a supported user-supplied installation. The existing build scripts generate the runtime locally.

The Windows launcher offers Vulkan, Direct3D 9, and Direct3D 11. Actual backend
compatibility depends on the adapter, driver, and features in use.

## Reporting bugs and glitches

Open a **GitHub Issue** once you have access. Include the build identifier,
Windows version, backend, resolution and aspect ratio, stage and area, and the
steps that reproduce the issue. Screenshots or a short clip help with visual
bugs. Redact sensitive paths or identifiers before sharing a relevant log
excerpt. Follow the [contribution guide](CONTRIBUTING.md) for scope and the
[security policy](SECURITY.md) for private vulnerability reports.

## FAQ

**Where are the downloads?**  
The current milestone is source preparation. Builds are generated locally
from a supported copy supplied by the user.

**Does it include Ragnarok Battle Offline?**  
You supply your own copy. The builder reads it and writes generated files to a
separate directory. See the [content policy](docs/legal/CONTENT_POLICY.md).

**Which platforms are in scope?**  
Windows x86-64 is the current target.

**Why might a feature request be declined?**  
Maintainer time goes toward compatibility, reproducible fixes, and performance.
Requests to add unrelated features or change the original mechanics can be
declined so that work stays aligned with those goals.

**How will tester updates work?**  
The [update design](docs/development/UPDATES.md) separates access to the private
source repository from access to signed tester packages.

## Project documentation

- [Architecture](docs/architecture/OVERVIEW.md) and [specification](docs/PROJECT_SPECIFICATION.md)
- [Compatibility](docs/compatibility/COMPATIBILITY_MATRIX.md) and [development log](docs/development/CHANGELOG.md)
- [GitHub preparation audit](docs/development/GITHUB_PREPARATION.md)
- [License](LICENSE) and [third-party notices](THIRD_PARTY_NOTICES.md)
