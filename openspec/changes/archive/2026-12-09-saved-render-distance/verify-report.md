# Verification — 2026-12-09

## Commands

Run in the worktree of the change, after touching the sources (the build
directory is shared between worktrees).

| Command | Result |
|---|---|
| `cargo fmt --check` | pass |
| `cargo test --lib` | 1027 passed, 0 failed (3 new) |
| `cargo test --test integration_tests` | 21 passed, 1 ignored |
| `cargo test --doc settings -- --test-threads=1` | 3 passed |
| `cargo check --examples` | pass, no warnings |
| `cargo check --lib --no-default-features` | pass |

## Tests that failed first

The three tests were written before the code. With the comparison in world
units (the code of `dev`, restored temporarily after the fix to check again),
two failed with `(144.0, 176.0)` where `(150.0, 200.0)` was expected:

- `a_saved_count_equal_to_the_configured_one_rounded_keeps_both_distances`
- `saving_unchanged_settings_keeps_the_configured_distances_at_the_next_start`
  (the scenario of the issue through `SettingsPlugin`: a `SaveSettingsRequest`
  at the defaults writes 9 chunks, and a second app on the same file starts)

`a_saved_count_different_from_the_configured_one_replaces_both_distances`
passed before and after: it pins that a real change is still applied.

## Scenarios

| Scenario | Test |
|---|---|
| Same render distance | `a_render_distance_equal_to_the_configured_one_keeps_the_unload_distance` (existing) |
| Load distance that is not whole chunks | `a_saved_count_equal_to_the_configured_one_rounded_keeps_both_distances`, `saving_unchanged_settings_keeps_the_configured_distances_at_the_next_start` |
| Different render distance | `a_saved_count_different_from_the_configured_one_replaces_both_distances` |

## Not checked

- No window was opened. Nothing drawn changes: the settings screen shows
  `9 chunks` for both 144 and 150 units, so a screenshot cannot tell the two
  apart. The restart is covered by the end-to-end test above.
- Clippy (not installed locally), the MSRV lane and `--all-features`; left to
  CI.
