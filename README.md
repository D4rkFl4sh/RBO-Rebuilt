# RBO-Native

### Ragnarok Battle Offline — Native Recompilation

![Rust](https://img.shields.io/badge/Rust-Native-orange?logo=rust)
![Windows](https://img.shields.io/badge/Windows-x86--64-blue)
![License](https://img.shields.io/badge/License-MIT-green)
![Status](https://img.shields.io/badge/Status-Work%20in%20Progress-yellow)

**[Features](#features) · [Development Status](#development-status) · [Get Started](#get-started) · [FAQ](#frequently-asked-questions) · [Documentation](#documentation)**

RBO-Native is an unofficial, non-commercial fan project that uses static recompilation and Rust to run **Ragnarok Battle Offline** on modern Windows PCs. The goal is to preserve the original controls, timing and gameplay while improving compatibility and performance.

> [!IMPORTANT]
> You need your own supported copy of Ragnarok Battle Offline. This repository contains no original game assets or executables. The project is independent of Gravity, French-Bread and the original developers and publishers.

> [!WARNING]
> **Development version 0.2.0** · Private testing only. A maintainer has played through the base game to the credits. Crashes, visual issues and performance drops remain under investigation. Back up your saves before testing.

## Features

- Windows x86-64 runtime with Vulkan, Direct3D 11 and legacy Direct3D 9.
- Direct 4:3 rendering and experimental native 16:9 support.
- Fixed-step simulation targeting 120 updates per second, with independent rendering after the opening.
- Optional diagnostic logs with frame rates, update rates and 1% lows.

## Launcher

Use the Windows launcher to configure display mode, graphics API, controls, volume, pause on focus loss and logging. The developer Builder creates local builds and Portable packages. Enrolled testers can check for signed updates from a separate private channel without access to this repository.

## Development Status

**Overall checkpoint progress** `████░░░░░░` **40%** · December 1, 2026

| Accepted checkpoint | Progress | Points |
| --- | --- | ---: |
| Foundation and source protection | `██████████` | 4/4 |
| Reference and startup audit | `██████████` | 6/6 |
| Translation viability | `██████████` | 10/10 |
| Execution context and minimum services | `██████████` | 15/15 |
| Startup and title | `███░░░░░░░` | 5/15 |
| Remaining milestones | `░░░░░░░░░░` | 0/50 |

The [checkpoint score](docs/development/PROJECT_PROGRESS.json) tracks formally accepted work. Gameplay results are recorded separately.

| Area | Current evidence or next check |
| --- | --- |
| Base campaign | Stages 1–8 completed in a maintainer playthrough |
| View Ranking | Validate Character Stats and best times after restarting |
| Replays | Validate recording, listing, playback and return to title |
| Stability | Retest Stage 7, Area 9 on the affected tester PC |
| Performance | Compare combat in Stage 6, Area 4 and Stage 8 across hardware |
| Expansions | Pending separate validation |

**Milestone 0.5.0** requires working base-game features, performance improvements and fixes for most known visual issues. The performance targets are a 100 FPS 1% low on the reference PC, over 60 FPS on tester PCs and 120 simulation updates per second.

## Get Started

### Downloads

There are no GitHub releases. Testers receive their initial Portable privately. Use **Actualizar** in the launcher for subsequent updates.

### Windows development

1. Install the Windows x64 MSVC build tools and the [pinned Rust toolchain](rust-toolchain.toml).
2. Run `cargo test --workspace --locked` and `python -m unittest discover -s tests/unit -p "test_*.py"` for synthetic checks.
3. Follow the [Builder guide](docs/development/LAUNCHER.md) to select the base executable and create a separate local build. Keep the original installation intact.

## Frequently Asked Questions

**How do I report a crash or visual glitch?**

Open [Issues](../../issues/new/choose) and include the build version, Windows version, CPU, GPU, graphics API, resolution, stage, area and exact steps. Describe what you expected and what happened. Share only relevant, redacted diagnostic excerpts. Testers without repository access can send the report privately to the maintainer.

**Why are most feature requests declined?**

The priority is reproducing the base game reliably. New mechanics and unrelated features take time away from compatibility testing and make comparisons with the original harder.

**Can I contribute?**

Start with a reproducible issue. Review the [contribution guide](CONTRIBUTING.md) before submitting code. Report security concerns [privately](SECURITY.md).

## Documentation

[Architecture](docs/architecture/OVERVIEW.md) · [Roadmap](docs/development/PROJECT_PHASES.md) · [Testing channel](docs/development/UPDATES.md) · [Changelog](CHANGELOG.md) · [Content policy](docs/legal/CONTENT_POLICY.md)

## Acknowledgements

Thanks to the original creators of Ragnarok Battle Offline and to the testers who reproduce issues across different PCs.

## License & Copyright

Original project code is licensed under the [MIT License](LICENSE), copyright 2026 D4rkFl4sh. The original game, artwork, audio, trademarks and other third-party material remain the property of their respective owners. See [third-party notices](THIRD_PARTY_NOTICES.md).
