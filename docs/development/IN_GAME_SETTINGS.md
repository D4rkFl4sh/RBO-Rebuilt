# In-game Settings

## Current prototype

The title menu places **Settings** between **View Ranking** and **Exit**. Confirm opens a page with one action, **Back to Title**. Returning restores the selection to Settings. The prototype pauses the title's attract timer while the page is open. It has no editable options or preference storage of its own.

The title hooks in [title_settings.rs](../../crates/rbo-runtime/src/title_settings.rs) reuse the title's input, confirmation sound, background and selection states. The recompilation checks for the expected original routines before adding the hooks through [aot.rs](../../crates/rbo-recomp/src/aot.rs).

## Visual evidence

In the two screenshots supplied on December 13, 2026, the selection emphasis moves from View Ranking to Settings. The new row stays centered. Compare the highlighted label in each screenshot to judge the lettering without the dimmed tint. Settings has a visibly different letter shape, spacing and outline from the original title labels. The Japanese and English portions also differ in their relative size and spacing. Matching the height alone cannot make those differences disappear.

Settings uses the glyphs from the name-entry font (DF_SOUW5_12), with separate widths for each letter, a two-texel outline and a rightward slant. The compact sprite increased from 89 by 17 to 97 by 19 logical pixels around the same center. These values describe the current implementation. The original title lettering's exact font and artwork treatment remain unverified. The screenshots establish the remaining visual gap. Navigation and persistence require their own checks.

## Planned in-game options

| Option | Scope |
| --- | --- |
| Resolution | Select the game resolution. |
| Window Mode | Select the game window mode. |
| Volume | Adjust Master, SFX and Music independently. |
| Controls | Configure Player 1, Player 2 and Player 3 separately. |
| Graphics API | Select the graphics backend. Changes require a game restart. |
| Pause on Focus Loss | Choose whether the game pauses when its window loses focus. |

## Implementation notes

- Reuse the launcher preference fields and validation so both interfaces agree on names, values and defaults. The current controls and saved fields are documented in the implementation of [rbo_launcher.ps1](../../scripts/rbo_launcher.ps1).
- Start with one existing setting such as **Master Volume**. Trace its runtime handler, then verify that a change takes effect, survives returning to the title and persists across a restart. Confirm that the launcher sees the same value afterward.
- Mark Graphics API changes as pending until the game restarts. Verify when each remaining setting can take effect before exposing it.
- Define how Apply, Cancel and Back handle pending edits. Preserve unrelated preferences when saving and keep the existing title navigation and attract-mode behavior.
- Validate keyboard and controller navigation, selected and dimmed labels, and readability in 4:3 and 16:9. Test both development and portable installs before treating the menu as ready.

The first option and how edits are confirmed are proposals. The current scope ends at documenting the prototype and the visual comparison.
