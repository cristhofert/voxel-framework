# A saved render distance keeps a load distance that is not whole chunks

Issue #163, seen while fixing #161. With `SettingsPlugin` and a configured
load distance that is not a multiple of 16, such as the default 150 world
units (9.375 chunks):

1. The player leaves the settings screen without pressing anything. The menu
   sends `SaveSettingsRequest`, and `capture` saves `render_distance_chunks: 9`.
2. At the next start, `PersistedSettings::apply` compares 9 × 16 = 144 with
   the configured 150, finds them different, and sets the load distance to
   144 and the unload distance to 176 (from 150 and 200).

The distances change although the player chose nothing.

Scope:

- `apply` compares the saved count with the configured load distance in
  whole chunks (the same rounding `capture` uses). When they match, both
  distances are kept, as they already were for exact matches.
- A different count is applied as before.
- Out of scope: writing the file only when a value changed. It would not fix
  the case where the player changes another setting, since the render
  distance is saved with it.

Consumer impact:

- No API changes.
- Visible, intended: a game whose load distance is not a whole number of
  chunks keeps it across restarts with saved settings. A saved count equal
  to the configured one rounded no longer moves the distances.
- Games whose load distance is a whole number of chunks: no difference.

Affected modules: `src/settings.rs`.

Rollback: the file format is unchanged. Reverting restores the comparison in
world units.
