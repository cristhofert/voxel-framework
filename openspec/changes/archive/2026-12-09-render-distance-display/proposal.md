# The settings screen shows the render distance in effect

Issue #161, seen while verifying #150. With the default
`WorldConfig::load_distance` of 150 world units (9.375 chunks), the settings
screen shows **10 chunks**: `spawn_settings_menu` rounds an odd count up to
an even one. `PersistedSettings::capture` saves 9. At the next start the
screen again shows 10 while the file says 9. The first arrow press then
skips the shown value: up goes to 12, not from 10 to 12 but from 9 rounded
to 10.

The screen, the file and the distance in effect must say the same thing.

Scope:

- The screen shows the load distance in whole chunks exactly as `capture`
  saves it: rounded and limited to 4–32, odd counts included. One helper
  computes it for both.
- The arrows move to the next even count up or down: an odd count reaches its
  even neighbor (9 → 10 or 8), an even count moves by two as before.
- The configured load distance is not snapped while the player does not
  press an arrow.
- Out of scope: that a saved 9 becomes a load distance of 144 at the next
  start (whole chunks are the unit of the file, as before); saving when the
  player leaves the screen without changing anything.

Consumer impact:

- No API changes. `PersistedSettings::render_distance_chunks` was already a
  plain `u32`; its rustdoc no longer says "even values only".
- Visible, intended: a game whose load distance is an odd number of chunks
  sees that number on the settings screen; the first arrow press moves by one
  chunk.
- Even counts: no difference.

Affected modules: `src/ui/pause_menu.rs`, `src/settings.rs`.

Rollback: the file format is unchanged. Reverting restores the even display.
