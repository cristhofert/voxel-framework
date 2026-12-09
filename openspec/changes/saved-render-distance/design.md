# Design

## Compare in chunks rather than save less often

The issue offered two options: write the file only when a value changed on
the settings screen, or compare in whole chunks in `apply`. The first does
not cover a player who changes the field of view only: the render distance
is saved with it and the problem returns at the next start. The second fixes
every path, including a file written by the game with `capture` and `save`.

## Same rounding as capture

`apply` uses `settings::render_distance_chunks` (added in #161), the helper
that `capture` and the settings screen use. A file that `capture` wrote for
the configured distance therefore always matches it, whatever the distance.
A configured distance outside 4–32 chunks is limited by the same helper, so a
saved `32` keeps a configured 1000 chunks.

## No schedule or generic changes

Only the comparison inside `apply` changes; `load_settings_system` keeps its
order.
