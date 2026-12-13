<h1 align="center">RBO-Native</h1>
<p align="center"><strong>Ragnarok Battle Offline — Native Recompilation</strong></p>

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
  <a href="#credits--acknowledgements">Credits</a>
</p>

<p align="center">
  <a href="docs/media/cover.png"><img src="docs/media/cover.png" width="100%" alt="Ragnarok Battle Offline cover artwork"></a>
</p>

**RBO-Native** brings *Ragnarok Battle Offline* to modern Windows PCs through static recompilation. It translates the original game code ahead of time and rebuilds the services the game needs in **Rust**, the project's primary and long-term language. The goal is to preserve the feel of combat, timing and controls while improving compatibility, performance and presentation.

> [!NOTE]
> **Independent Fan Project**<br>
> RBO-Native is an unofficial, independent, non-commercial fan project. It is not affiliated with, endorsed by, or sponsored by Gravity, French-Bread, or the original game's developers and publishers.

> [!IMPORTANT]
> **Original Game Required**<br>
> RBO-Native does not distribute original game files or assets. Users must provide their own supported copy of Ragnarok Battle Offline.

> [!WARNING]
> **Work in Progress**<br>
> A maintainer has completed the base campaign through the credits. This development build still has crashes, graphics issues and performance drops. Back up your saves before testing.

## Download

There is **no public download**. Invited testers receive a Portable package privately and can check for updates in the app. A supported copy of the original game is required.

## Screenshots

<p align="center">
  <a href="docs/media/gameplay-stage2.png"><img src="docs/media/gameplay-stage2.png" width="48%" alt="A player character in a forest clearing"></a>
  <a href="docs/media/gameplay-stage4.png"><img src="docs/media/gameplay-stage4.png" width="48%" alt="Ready prompt before an orc encounter in the forest"></a><br>
  <a href="docs/media/tavern-menu.png"><img src="docs/media/tavern-menu.png" width="48%" alt="Play and character options in the tavern"></a>
  <a href="docs/media/tavern-stats.png"><img src="docs/media/tavern-stats.png" width="48%" alt="Thief character distributing status points"></a>
</p>
<p align="center"><sub>Forest gameplay · Orc encounter · Tavern menu · Character stats<br>Open any screenshot to view it at full resolution.</sub></p>

## Features

- **Native runtime** — Rust host services and locally recompiled game code.
- **Display** — windowed, fullscreen and borderless fullscreen modes. Resolution options include 1280×960, 1920×1080 and 3840×2160 on compatible displays.
- **Presentation** — direct 4:3 rendering and experimental native 16:9 widescreen.
- **Graphics** — Vulkan, Direct3D 11 and legacy Direct3D 9. OpenGL is a future target.
- **Timing** — simulation targets 120 updates per second independently of rendering after the opening.
- **Performance** — parallel resource decoding, faster paths for animation math and optional frame-time diagnostics. Loading and combat performance still vary by PC.
- **Input** — configurable keyboard controls. Controller support and the original local multiplayer experience still need end-to-end verification.
- **Game content** — the base campaign is playable. Support for all three expansions is a future goal.

## Status

<p align="center">
  <img src="docs/media/overall.svg" width="420" alt="Overall · 40% (40/100 points)"><br>
  <sub>40 of 100 weighted points · December 1, 2026</sub>
</p>

<details>
<summary>How the 40 points were earned</summary>

<p align="center">
  <img src="docs/media/foundation.svg" width="420" alt="Foundation and runtime · 100% (35/35 points)"><br>
  <sub>F0–F3 · 35 of 35 points</sub><br><br>
  <img src="docs/media/startup.svg" width="420" alt="Startup and title · 33% (5/15 points)"><br>
  <sub>F4 · 5 of 15 points</sub>
</p>

The remaining phases (F5–F8) account for 50 points. None had been formally awarded at this checkpoint.

</details>

The [checkpoint record](docs/development/PROJECT_PROGRESS.json) predates the completed playthrough. It measures accepted milestones. A newer overall percentage has yet to be established.

**Development update · December 12, 2026**

| Area | What we know |
| --- | --- |
| Recompilation | The translated runtime reaches the credits. Some execution paths still need testing. |
| Base game | View Ranking, saved best times and replay recording and playback await validation. Expansion compatibility remains unverified. |
| Performance | Crowded fights can cause visible slowdowns. Testing focuses on Stage 6, Area 4 and Stage 8 across different PCs. |
| Graphics | Vulkan artifacts have been reported on integrated graphics. Some widescreen backgrounds and enemy effects still render incorrectly. |
| Stability | A missing translation linked to a Stage 7, Area 9 crash has been added. A retest on the affected PC is pending. |

**Found a bug?** [Open an issue](https://github.com/D4rkFl4sh/RBO-Native/issues/new/choose) with your build, hardware, graphics API, resolution, stage, area and steps to reproduce it. Testers without repository access can contact the maintainer privately. Remove personal details from diagnostic excerpts.

## Supported Platforms

**Windows x86-64** is the current target. Linux support and ARM64 builds are future goals.

## Project Vision

The goal is to preserve 100% of the original experience while improving performance on modern hardware, supporting more graphics APIs and making future ports easier. **v0.7.0** targets full compatibility with the base game and all three expansions.

After **v1.0.0**, the project may explore native localization tools, cosmetic mods, and online multiplayer with peer-to-peer connections, rollback netcode and lobbies for up to three players. Mods would be limited to cosmetic changes that preserve gameplay mechanics.

## Contributors

| 👤 [D4rkFl4sh](https://github.com/D4rkFl4sh) | 🤖 Codex |
| --- | --- |
| Project creator, director, code reviewer and maintainer | AI-assisted development, static recompilation, implementation and technical analysis |

**RBO-Native is a vibe-coded project. AI handles the recompilation, while D4rkFl4sh reviews the code and directs the project.**

## Languages

<img src="https://dummyimage.com/16x16/dea584/dea584.png" width="76.594%" height="12" alt=""><img src="https://dummyimage.com/16x16/3572A5/3572A5.png" width="16.424%" height="12" alt=""><img src="https://dummyimage.com/16x16/012456/012456.png" width="6.532%" height="12" alt=""><img src="https://dummyimage.com/16x16/555555/555555.png" width="0.294%" height="12" alt=""><img src="https://dummyimage.com/16x16/1a5e9a/1a5e9a.png" width="0.077%" height="12" alt=""><img src="https://dummyimage.com/16x16/aace60/aace60.png" width="0.050%" height="12" alt=""><img src="https://dummyimage.com/16x16/DA3434/DA3434.png" width="0.022%" height="12" alt=""><img src="https://dummyimage.com/16x16/f34b7d/f34b7d.png" width="0.006%" height="12" alt="">

<img src="https://dummyimage.com/16x16/dea584/dea584.png" width="10" height="10" alt=""> **Rust** 76.594% · <img src="https://dummyimage.com/16x16/3572A5/3572A5.png" width="10" height="10" alt=""> **Python** 16.424% · <img src="https://dummyimage.com/16x16/012456/012456.png" width="10" height="10" alt=""> **PowerShell** 6.532% · <img src="https://dummyimage.com/16x16/555555/555555.png" width="10" height="10" alt=""> **C** 0.294% · <img src="https://dummyimage.com/16x16/1a5e9a/1a5e9a.png" width="10" height="10" alt=""> **WGSL** 0.077% · <img src="https://dummyimage.com/16x16/aace60/aace60.png" width="10" height="10" alt=""> **HLSL** 0.050% · <img src="https://dummyimage.com/16x16/DA3434/DA3434.png" width="10" height="10" alt=""> **CMake** 0.022% · <img src="https://dummyimage.com/16x16/f34b7d/f34b7d.png" width="10" height="10" alt=""> **C++** 0.006%

<sub>GitHub Linguist · December 12, 2026 · Share of source bytes in <a href="https://github.com/D4rkFl4sh/RBO-Native/tree/3eb6dc4">3eb6dc4</a>. Locally generated game code is excluded. Very small shares may be narrower than one pixel.</sub>

## Credits & Acknowledgements

Thanks to French-Bread and the original creators of *Ragnarok Battle Offline* for the game this project aims to preserve.

Two Rust projects informed the technical approach. These credits acknowledge research and design inspiration without implying code reuse.

- **[Theseus](https://github.com/evmar/theseus)** translates DOS and Win32 executables. Comparing its register flags and floating-point results against reference cases helped define RBO-Native's CPU accuracy checks.
- **[Overbright](https://github.com/j0braun/overbright)** reimplements *Need for Speed: Underground 2* in Rust. Its documentation of timing and intentional behavior changes informed how RBO-Native tracks differences from the original.

## Documentation

[Architecture](docs/architecture/OVERVIEW.md) · [Project Specification](docs/PROJECT_SPECIFICATION.md) · [Development Roadmap](docs/development/PROJECT_PHASES.md) · [Changelog](CHANGELOG.md) · [Compatibility Matrix](docs/compatibility/COMPATIBILITY_MATRIX.md) · [Content Policy](docs/legal/CONTENT_POLICY.md) · [License](LICENSE)

## License

RBO-Native's own redistributable code is available under the [MIT License](LICENSE). The license does not cover original game assets, artwork, music, sound effects, trademarks or game data. These remain the property of their respective owners.

---

<p align="center"><strong>Made by D4rkFl4sh</strong></p>
