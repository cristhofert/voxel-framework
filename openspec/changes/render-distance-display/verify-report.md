# Verification — 2026-12-09

## Commands

Run in the worktree of the change, after touching the sources (the build
directory is shared between worktrees).

| Command | Result |
|---|---|
| `cargo fmt --check` | pass |
| `cargo test --lib` | 1022 passed, 0 failed (1 new, 1 rewritten) |
| `cargo test --test integration_tests` | 21 passed, 1 ignored |
| `cargo test --doc settings -- --test-threads=1` | 3 passed |
| `cargo test --doc pause_menu -- --test-threads=1` | 7 passed |
| `cargo check --examples` | pass, no warnings |
| `cargo check --lib --no-default-features` | pass |

## Tests that failed first

Both were written or rewritten before the code, and both failed:

- `the_settings_menu_shows_the_render_distance_that_is_saved`: the label was
  `10 chunks`, expected `9 chunks` (with `capture` saving 9).
- `render_distance_steps_by_two_chunks_within_limits`: from 150 world units
  the increase gave 12, expected 10.

## Scenarios

| Scenario | Test |
|---|---|
| Default load distance | `the_settings_menu_shows_the_render_distance_that_is_saved` |
| Arrows from odd and even counts | `render_distance_steps_by_two_chunks_within_limits` |

"Opening the screen MUST NOT change the load distance": `spawn_settings_menu`
only reads `WorldConfig` (`Option<Res<_>>`), and the window run below kept the
distance at 9 chunks until the first press.

## Looked at in a window

`basic_world --features automation -- --world render_distance --game-settings
--automation examples/automation/render_distance.json`, after removing
`worlds/render_distance`, 1280×720. `report.json`: `ok: true`, 17 steps.

- `render-distance-default.png`: the Render Distance row shows `9 chunks`,
  centered between its arrows like the other values; no row moved or wrapped.
- `render-distance-stepped.png`, after two presses of the increase arrow (the
  script waited for `10 chunks` and then `12 chunks`): the row shows
  `12 chunks`, the other rows are unchanged.
- `worlds/render_distance/settings.json` after leaving the screen:
  `render_distance_chunks: 12`, the value on screen.

The "before" is the run recorded in `docs/verification/game-settings.md`
("Seen on the way") and the issue: `10 chunks` on screen, 9 in the file.

## Not checked

- A start with a saved odd count (for example 9) in a window; the label uses
  the same helper as the test above.
- `minetest`, whose configured load distance is 150 as well.
- Clippy (not installed locally), the MSRV lane and `--all-features`; left to
  CI.
