# Design

## Show the value in effect, do not snap the configuration

The issue offered two options: show odd counts, or snap the configured
distance to the menu's even steps at load or when the menu opens. Snapping
would change a distance the game configured (150 → 160 units, with a new
unload distance) without the player touching anything. The owner of the
repository chose to show the value in effect (2026-12-09).

## One helper

`settings::render_distance_chunks(load_distance) -> u32` (crate-private)
rounds to whole chunks and limits to 4–32. `PersistedSettings::capture`,
`spawn_settings_menu` and `step_render_distance_chunks` all use it, so the
screen and the file cannot drift apart again.

## Stepping

The menu keeps its even grid: from `c`, increase goes to `(c / 2 + 1) * 2`
and decrease to `(c - 1) / 2 * 2`, then the result is clamped to 4–32. For
an even `c` that is ±2, as before; for an odd one it is the even neighbor.
`c` is at least 4, so the subtraction cannot underflow.

## No schedule or generic changes

Only the label text and the step function change.
