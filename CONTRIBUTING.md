# Contributing

Thank you for your interest in RBO Native.

## Before contributing

- Read `README.md`, `docs/PROJECT_SPECIFICATION.md`, and `docs/legal/CONTENT_POLICY.md`.
- Do not submit original game files, extracted assets, proprietary code, or data dumps.
- Submit only work you are authorized to contribute.
- Keep changes focused and explain their motivation.

## Development workflow

1. Open or identify an issue describing the problem or proposal.
2. For architectural changes, propose an ADR before implementation.
3. Create a focused branch.
4. Add tests for new behavior and regressions.
5. Run formatting, build, and tests locally.
6. Open a pull request with scope, evidence, and limitations.

## Code expectations

- Rust for current tooling/runtime experiments; generated-code language remains experimental.
- Follow ADR-0002; C++20/CMake is the historical scaffold.
- Keep justified `unsafe` small, documented, and tested; use safe interfaces where possible.
- Update `docs/development/CHANGELOG.md` for every change.
- Prefer clear ownership and explicit lifetimes.
- Avoid undefined behavior and unchecked parsing.
- Validate all offsets, lengths, arithmetic, and external input.
- Keep platform-specific code isolated.
- Do not claim compatibility without reproducible evidence.

## Commit guidance

Use concise imperative commit subjects, for example:
- `Add bounded reader abstraction`
- `Document asset inventory workflow`
- `Add malformed header parser tests`

## Pull request checklist

- [ ] No game content or proprietary material included.
- [ ] Tests added or updated.
- [ ] Build and tests pass.
- [ ] Documentation updated.
- [ ] Compatibility claims include evidence.
- [ ] Third-party dependencies and licenses recorded.

## Feature requests

Use Issues for reproducible bugs, visual glitches, and proposals with a clear
link to the roadmap. Include the build identifier, backend, Windows version,
display settings, stage and area, expected behavior, and observed behavior.
Keep access tokens, personal saves, private tester logs, and game assets out
of attachments.

The maintainer may decline requests that expand scope, change original
mechanics, duplicate roadmap work, or take time away from compatibility and
performance fixes. A targeted report is useful even when a proposed fix falls
outside the current milestone.
