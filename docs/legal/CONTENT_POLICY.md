# Content and Distribution Policy

## Core rule

The repository distributes original RBO Native code and documentation only. It does not distribute Ragnarok Battle Offline or any third-party game content.

## Never commit

- Original game installers, archives, executables, DLLs, or proprietary libraries.
- Extracted sprites, textures, backgrounds, animations, fonts, music, sound effects, voice recordings, videos, or scripts.
- Game data archives or converted copies of their contents.
- Translated/generated source code derived from the original executable, and its compiled output.
- Memory dumps or logs that reproduce protected content.
- User save files or installation directories unless a specific, reviewed test fixture is demonstrably original and redistributable.

## User-supplied data

The application may support selecting a local game directory. The application should:
- Make the directory selection explicit.
- Require read-only access to original files; write derived builds into a separate directory.
- Avoid uploading game data.
- Avoid including game data in crash reports or telemetry.
- Explain what local caches are created and how to remove them.
- Validate input as untrusted data.

## Documentation and reverse-engineering notes

Document technical facts, file structure metadata, algorithms, and independently obtained behavioral observations only to the extent permitted by applicable law. Do not paste copyrighted source code or reproduce expressive game content in documentation.

## Contributions

Contributors must have the right to submit their contributions and must not submit proprietary game assets or code. Maintainers may remove questionable material pending review.

## Important limitation

This policy is a project safeguard, not a legal opinion or guarantee. Rules governing reverse engineering, interoperability, circumvention, copyright exceptions, trademarks, and end-user license terms differ by jurisdiction. Obtain appropriate legal review before public distribution.
