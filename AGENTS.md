# RBO-Native working instructions

- The user directs the project and validates gameplay, presentation and controls. Read docs/PROJECT_SPECIFICATION.md and current architecture decisions before changing the architecture.
- Treat the specified original installation as read-only. Never run the game there or write, rename, delete or convert anything inside it.
- Keep locally derived files in ignored directories. Never distribute game resources, executables or generated game code. Upload the repository only with the user's authorization after a playable demonstration.
- Do not use DeepSeek.
- Store downloaded tools under C:\Decompiler\Projects\tools, preferably in rbo-native. Record the source, version or commit and any local adaptations. Keep tools out of the original installation and this repository.
- Update docs/development/CHANGELOG.md for each change. Record the purpose, files created or modified, checks, results, limitations, outstanding work, tool installations and configuration changes.
- Never claim an unperformed test. Compiling, generating code or opening a window does not establish game compatibility.
- Organize analyzed and generated functions by responsibility. Document the group, source address, inputs, effects and confidence. Keep address-based references and distinguish hypotheses from original symbols. Separate local derived function bodies from publishable metadata.
- Report Codex usage only on explicit request (2026-11-30). Use actual readings without saving identifiers.

## Testing agreements

- Since 2026-11-25, the user performs all visual tests. Prepare executables and instructions. Do not open viewers or automate visual inspection. Compilation and static checks without launching the game are allowed.
- The 2026-11-30 exception allowed reproducing Start Game crashes using the built executable and controlling its interface to reduce manual repetition. It never authorized running the original installation. The user retains gameplay acceptance and final comparison with the original.
- During the subsequent coordinated test the assistant starts the executable and reviews logs while the user presses Numpad4. Do not send input or control the window during that test. Do not restart automation without new instructions.
- After preparing and checking a fix, report the result briefly. Do not require an activation word or advance notice. Never automatically open the game or send inputs after compilation.
- During Start Game testing the user skips the opening with Numpad4/Button1 during logos. Record that route. Missing opening playback on this route is expected.
- Confirmed 2026-12-01, the user starts the game and skips the logos manually. Read complete logs after the user reports completion or closure. Live monitoring is only needed for a failure that might leave no evidence in the log.
- Start cleanup only when requested. The five-hour quota trigger and fixed 150 GB limit were retired. Do not create monitors, periodic reminders or automatic cleanup for those thresholds. Keep the project tidy and lightweight while preserving progress, evidence and reproducibility.
