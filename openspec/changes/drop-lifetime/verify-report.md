# Verification — 2026-12-06

## Commands

Run in the worktree of the change, on the code of this pull request.

| Command | Result |
|---|---|
| `cargo fmt --check` | pass |
| `cargo test --lib` | 978 passed, 0 failed (969 before the change) |
| `cargo test --test integration_tests` | 21 passed, 1 ignored |
| `cargo test --doc items::` | 17 passed |
| `cargo check --examples` | pass, no warnings |
| `cargo check --lib --no-default-features` | pass, no warnings |

The README is not compiled by the doctests of the crate. Its new snippet
("How long drops stay") was compiled and run once through a temporary
`include_str!` that is not part of this change.

## Tests that failed first

The nine tests were written before the code, with `DropLifetime` declared
and not read anywhere. Seven failed in that state, each with the old
lifetime where the chosen one was expected (60 for 300, 60 for 15, 600 for
900), and the "forever" test with the drop gone:

- `the_drop_of_a_broken_voxel_lasts_what_the_game_chose`
- `a_drop_made_by_the_game_lasts_what_the_game_chose`
- `a_new_drop_lifetime_applies_to_later_drops_only`
- `a_drop_that_lasts_forever_is_never_expired`
- `a_drop_lifetime_of_the_game_applies_to_the_drops_of_a_death`
- `a_drop_lifetime_of_the_game_wins_over_the_lifetime_of_the_death_config`
- `with_a_drop_lifetime_every_drop_lasts_the_same`

Two passed from the start because they describe what must not change:
`no_plugin_inserts_a_drop_lifetime` and
`a_lifetime_the_game_sets_after_the_spawn_wins`. Neither was seen failing.

## Scenarios and tests

| Scenario | Test |
|---|---|
| The drop of a broken voxel | `the_drop_of_a_broken_voxel_lasts_what_the_game_chose` |
| A drop made by the game | `a_drop_made_by_the_game_lasts_what_the_game_chose` |
| The drops of a death | `a_drop_lifetime_of_the_game_wins_over_the_lifetime_of_the_death_config`, `a_drop_lifetime_of_the_game_applies_to_the_drops_of_a_death` |
| All alike | `with_a_drop_lifetime_every_drop_lasts_the_same` |
| No resource | `no_plugin_inserts_a_drop_lifetime`, and the tests of 0.13.7 that expect 60 and 600 seconds, unchanged |
| A change applies to later drops | `a_new_drop_lifetime_applies_to_later_drops_only` |
| A lifetime set by the caller | `a_lifetime_the_game_sets_after_the_spawn_wins` |
| Forever | `a_drop_that_lasts_forever_is_never_expired` |

## Not checked

- Nothing was run in a window. The change draws nothing new; how long a
  drop stays on screen was checked only through the `lifetime` field and the
  expiry of the magnet system in tests.
- A zero or negative `secs` is documented as "disappears at once" from
  reading `magnet_system`; no test covers it.
- `--all-features`, the MSRV lane and Windows are left to CI.
