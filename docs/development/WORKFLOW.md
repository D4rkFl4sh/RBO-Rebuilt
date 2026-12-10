# Development Workflow

## Working rules

- Record every change in [the development log](CHANGELOG.md): actions, files,
  purpose, verification results, limitations, and next steps. Include tool setup.

- Keep the default branch buildable.
- Use feature branches for implementation.
- Write an issue or short design note before substantial work.
- Record architecture decisions as ADRs.
- Keep original game files outside the repository.
- Use synthetic fixtures for parser tests wherever possible.
- Never use a successful compile as proof of game compatibility.

## Research record template

For each investigated file type or behavior, record:
- Research ID
- Date and tool versions
- Source installation version/expansion (do not attach its files)
- Observation method
- Metadata observed
- Hypothesis
- Confidence level
- Alternative explanations
- Next validation step
- Legal/policy review needed

## Definition of done

A change is done when it builds, has appropriate tests, documents assumptions and limitations, follows the content policy, and does not overstate compatibility.
