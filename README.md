<h1 align="center">RBO-Rebuilt</h1>
<p align="center"><strong>Ragnarok Battle Offline — Rebuilt</strong></p>

<p align="center">
  <img src="https://img.shields.io/badge/RUST-364154" alt="Rust">
  <img src="https://img.shields.io/badge/WINDOWS-245ded" alt="Windows x86-64">
  <a href="LICENSE"><img src="https://img.shields.io/badge/MIT_LICENSE-138138" alt="MIT License"></a>
  <img src="https://img.shields.io/badge/WIP-a46106" alt="Work in Progress">
  <img src="https://img.shields.io/badge/Development-v0.2.0-8250df" alt="Development version 0.2.0">
</p>

<p align="center">
  <a href="#download">Download</a> ·
  <a href="#screenshots">Screenshots</a> ·
  <a href="#features">Features</a> ·
  <a href="#status">Status</a> ·
  <a href="#faq">FAQ</a> ·
  <a href="#support-me-on-ko-fi">Support me on Ko-fi</a> ·
  <a href="#credits--acknowledgements">Credits</a>
</p>

<p align="center">
  <a href="docs/media/cover.png"><img src="docs/media/cover.png" width="100%" alt="Ragnarok Battle Offline cover artwork"></a>
</p>

**RBO-Rebuilt** brings *Ragnarok Battle Offline* to modern Windows PCs through static recompilation. It translates the original game code ahead of time and rebuilds the services the game needs in **Rust**, the project's primary and long-term language. The goal is to preserve the feel of combat, timing and controls while improving compatibility, performance and presentation.

> [!NOTE]
> **Independent Fan Project**<br>
> RBO-Rebuilt is an unofficial, independent, non-commercial fan project. It is not affiliated with, endorsed by, or sponsored by Gravity, French-Bread, or the original game's developers and publishers.

> [!IMPORTANT]
> **Original Game Required**<br>
> RBO-Rebuilt does not distribute original game files or assets. Users must provide their own supported copy of Ragnarok Battle Offline.

> [!WARNING]
> **Work in Progress**<br>
> A maintainer has completed the base campaign through the credits. This development build still has crashes, graphics issues and performance drops. Back up your saves before testing.

## Download

Check [GitHub Releases](https://github.com/D4rkFl4sh/RBO-Rebuilt/releases) for public Windows setup packages. Setup recompiles the game locally from your own supported copy of Ragnarok Battle Offline. The same public release page serves testers and other users. Keep your existing UserData when moving to a new local installation.

## Screenshots

<p align="center">
  <a href="docs/media/title-screen.png"><img src="docs/media/title-screen.png" width="48%" alt="Ragnarok Battle Offline title screen"></a>
  <a href="docs/media/demonstration.png"><img src="docs/media/demonstration.png" width="48%" alt="Demonstration in Stage 1, Area 1"></a><br>
  <a href="docs/media/magician-stats.png"><img src="docs/media/magician-stats.png" width="48%" alt="Magician distributing status points in the tavern"></a>
  <a href="docs/media/stage1-area1.png"><img src="docs/media/stage1-area1.png" width="48%" alt="Magician in Stage 1, Area 1"></a>
</p>
<p align="center"><sub>Title screen · Demonstration · Character stats · Stage 1 gameplay<br>Open any screenshot to view it at full resolution.</sub></p>

## Features

- **Native runtime** — Rust host services and locally recompiled game code.
- **Display** — windowed, fullscreen and borderless fullscreen modes. Resolution options include 1280×960, 1920×1080 and 3840×2160 on compatible displays.
- **Presentation** — direct 4:3 rendering and experimental native 16:9 widescreen.
- **Graphics** — Vulkan, Direct3D 11 and legacy Direct3D 9. OpenGL is a future target.
- **Timing** — simulation targets 120 updates per second independently of rendering after the opening.
- **Performance** — parallel resource decoding, faster paths for animation math and optional frame-time diagnostics. Loading and combat performance still vary by PC.
- **Input** — configurable keyboard controls. Controller support and the original local multiplayer experience are available. Controller compatibility still varies by device.
- **Game content** — only the base game is currently supported. The three expansions are unavailable.
- **Online** — experimental peer-to-peer co-op with rollback. Lobby connection and character exchange have worked across PCs. A startup synchronization mismatch can prevent entry into the tavern. Online gameplay and progression across PCs still need validation.

## Status

**Overall progress · 62.6%**

<img src="docs/media/progress/overall.svg" alt="62.6%">

Last evaluated on 2026-12-13.

| Area | Share | Progress |
| --- | ---: | --- |
| Core & Base Game | 39% | <img src="docs/media/progress/core.svg" alt="78.5%"> |
| Graphics, Display & Audio | 17% | <img src="docs/media/progress/graphics.svg" alt="71.1%"> |
| Launcher & Distribution | 13% | <img src="docs/media/progress/distribution.svg" alt="66.8%"> |
| Performance & Stability | 17% | <img src="docs/media/progress/performance.svg" alt="63.5%"> |
| Expansions | 14% | <img src="docs/media/progress/expansions.svg" alt="3.2%"> |

See [Development Status](docs/development/STATUS.md) for the criteria, evidence and scoring method.

<details>
<summary>Detailed checkpoints</summary>

| Checkpoint | Share | Progress |
| --- | ---: | --- |
| C01 · Foundation & Architecture | 5% | <img src="docs/media/progress/C01.svg" alt="96.0%"> |
| C02 · Static Recompilation & Runtime | 12% | <img src="docs/media/progress/C02.svg" alt="85.0%"> |
| C03 · Base Game Functionality | 12% | <img src="docs/media/progress/C03.svg" alt="94.0%"> |
| C04 · Graphics APIs & Rendering | 8% | <img src="docs/media/progress/C04.svg" alt="68.0%"> |
| C05 · Display & Modern Presentation | 5% | <img src="docs/media/progress/C05.svg" alt="80.0%"> |
| C06 · Audio & Multimedia | 4% | <img src="docs/media/progress/C06.svg" alt="66.3%"> |
| C07 · Input & Local Multiplayer | 5% | <img src="docs/media/progress/C07.svg" alt="42.3%"> |
| C08 · Persistence, Rankings & Replays | 5% | <img src="docs/media/progress/C08.svg" alt="44.3%"> |
| C09 · Launcher, Builder & Updates | 8% | <img src="docs/media/progress/C09.svg" alt="73.3%"> |
| C10 · Distribution & Build Management | 5% | <img src="docs/media/progress/C10.svg" alt="56.5%"> |
| C11 · Performance & Optimization | 10% | <img src="docs/media/progress/C11.svg" alt="63.5%"> |
| C12 · Expansion Integration | 6% | <img src="docs/media/progress/C12.svg" alt="7.5%"> |
| C13 · Expansion Functionality | 8% | <img src="docs/media/progress/C13.svg" alt="0.0%"> |
| C14 · Stability & Fidelity | 7% | <img src="docs/media/progress/C14.svg" alt="63.5%"> |

</details>

## Supported Platforms

**Windows x86-64** is the current target. Linux support and ARM64 builds are future goals.

## Project Vision

The goal is to preserve 100% of the original experience while improving performance on modern hardware, supporting more graphics APIs and making future ports easier. **v0.7.0** targets full compatibility with the base game and all three expansions.

After **v1.0.0**, the project may explore native localization tools, cosmetic mods, and online multiplayer with peer-to-peer connections, rollback netcode and lobbies for up to three players. Mods would be limited to cosmetic changes that preserve gameplay mechanics.

## FAQ

### Why is the game in Japanese without the English patch?

I plan to build a native localization tool that lets anyone translate the game using its original assets, including its typography. That would make it easier for the community to create translations in more languages, such as English and Spanish.

### Why weren't all three expansions supported from the start?

When I started working on the recompilation, the base game had serious performance bottlenecks. Improving performance took priority then and remains a priority today. I want the game to run well on modest hardware and make it easier to port to other platforms in the future.

### Why isn't online multiplayer ready yet?

I'm working on synchronizing the game across PCs so each player can bring a character from their own local save. Rollback netcode is implemented, but multiplayer tests showed that synchronization and rollback still need work before online play is reliable.

### How do I report a bug or a performance problem?

1. Open **Settings** in the launcher and enable diagnostic logs.
2. Reproduce the problem, then close the game so the launcher can finish saving the logs.
3. Open the folder where RBO-Rebuilt is installed. Inside it, open **UserData** and find **logs.zip**. The full relative path is `UserData/logs.zip`.
4. Open [GitHub Issues](https://github.com/D4rkFl4sh/RBO-Rebuilt/issues/new/choose) and choose **Bug report** for crashes, visual glitches, or unexpected behavior, or **Performance report** for low FPS or APS, stuttering, or slow loading.
5. Enter your RBO-Rebuilt version and the steps to reproduce the problem. Include the stage, area, or menu if relevant. Review `logs.zip` for personal information before attaching it to the public issue.

The **Performance report** form also includes an optional field for your CPU, GPU, and RAM.

## Support me on Ko-fi

If you'd like to support RBO-Rebuilt, you can do so on [Ko-fi](https://ko-fi.com/temphex). Contributions are voluntary.

## Credits & Acknowledgements

Thanks to French-Bread and the original creators of *Ragnarok Battle Offline* for the game this project aims to preserve.

Two Rust projects informed the technical approach. These credits acknowledge research and design inspiration without implying code reuse.

- **[Theseus](https://github.com/evmar/theseus)** translates DOS and Win32 executables. Comparing its register flags and floating-point results against reference cases helped define RBO-Rebuilt's CPU accuracy checks.
- **[Overbright](https://github.com/j0braun/overbright)** reimplements *Need for Speed: Underground 2* in Rust. Its documentation of timing and intentional behavior changes informed how RBO-Rebuilt tracks differences from the original.

## Documentation

[Architecture](docs/architecture/OVERVIEW.md) · [Project Specification](docs/PROJECT_SPECIFICATION.md) · [Development Roadmap](docs/development/PROJECT_PHASES.md) · [Changelog](https://github.com/D4rkFl4sh/RBO-Rebuilt/releases) · [Compatibility Matrix](docs/compatibility/COMPATIBILITY_MATRIX.md) · [Content Policy](docs/legal/CONTENT_POLICY.md) · [License](LICENSE)

## License

RBO-Rebuilt's own redistributable code is available under the [MIT License](LICENSE). The license does not cover original game assets, artwork, music, sound effects, trademarks or game data. These remain the property of their respective owners.

---

<p align="center"><strong></strong></p>
