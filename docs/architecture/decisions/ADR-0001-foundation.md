# ADR-0001: Project Foundation

- Status: Historical initial baseline; incompatible language/runtime decisions superseded by ADR-0002
- Date: 2026-11-15

## Context

The project needs a portable, maintainable foundation before format research and runtime implementation begin.

## Decision

- Use C++20 and CMake as the initial language/build baseline.
- Separate application, portable engine, platform adapters, user-data handling, tools, and tests.
- Keep the repository private during foundation and research.
- Intend to license original project code under MIT after release-readiness review.
- Do not distribute original game files or assets.
- Treat Windows, Linux, and ARM64 as target platforms, not yet verified platforms.

## Consequences

The initial scaffold is intentionally small and does not select final graphics/audio backends. Compatibility work proceeds only after evidence and tests exist.
