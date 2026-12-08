# Verification — 2026-12-08

## Commands

Run in the worktree of the change, after touching the sources.

| Command | Result |
|---|---|
| `scripts/check-determinism.sh` | pass |
| `cargo fmt --check` | pass |
| `cargo check --all-targets` | pass, no warnings |
| `cargo check --lib --no-default-features` | pass, no warnings |
| `cargo test --lib` | 1021 passed, 0 failed |
| `cargo test --tests` | 1021 + 21 passed, 1 ignored |
| `cargo test --doc player -- --test-threads=1` | 13 passed |

Clippy is not installed on this machine; the CI runs it. `--all-features`,
the full doctests and the MSRV lane are left to the CI.

## Tests that failed first

With `player_resolve_collision` forced back to one step and one pass over
all voxels (the code of `origin/dev`), three of the four new tests failed:

- `a_fast_landing_in_a_long_frame_ends_on_the_surface_where_it_fell`
- `a_fast_landing_keeps_the_horizontal_movement_of_its_frame`
- `a_fast_flight_into_a_wall_in_a_long_frame_stops_at_the_wall`

`a_fast_landing_records_the_speed_of_the_fall` passed in that state; it
guards the impact speed (fall damage) against the sub-steps.

## Looked at in a window

`minetest` with the `automation` feature and `--automation-remote`, focus
and cursor grab given with `xdotool` as in `docs/verification/player-fall.md`.
A temporary `Update` system slept every frame to lower the frame rate, and a
second one logged the player position every 0.25 s; neither is part of the
change. "Before": `src/player/mod.rs` of `origin/dev` (the only framework
file this change touches); "after": this branch. Same driver both times: the
fall from the spawn point, then four teleports to 60 units high.

| Run | Frame rate | Before | After |
|---|---|---|---|
| sleep 70 ms | 10–16 FPS | every landing at `8.00 / 20.40 / 8.00` | same |
| sleep 115 ms | 5–9 FPS | every landing at `8.00 / 20.40 / 8.00` | same |

The teleported falls are lethal (only the first landing is immune), so the
player respawned at the spawn point and fell 40 units again; those landings
are the ones in the table. Respawn and fall damage worked in both builds.

**The sideways push of #141 did not reproduce in a window**, not even with
the old code at 5–9 FPS. The window run shows no regression; the evidence
that the bug is fixed is the deterministic tests above, which reproduce it
with an 83 ms frame.

## Not checked

- The exact conditions of the issue (frame time spikes on a loaded
  machine); the landing depth depends on where in the fall a frame ends.
- Where a lethal teleported fall lands before the respawn (not logged).
- Free-flight collisions at high speed in a window; covered by
  `a_fast_flight_into_a_wall_in_a_long_frame_stops_at_the_wall`.
- Mobs, which use their own collision.
