# Verification — 2026-12-06

## Commands

Run in the worktree of the change, on the code of this pull request.

| Command | Result |
|---|---|
| `cargo fmt --check` | pass |
| `cargo test --lib` | 940 passed, 0 failed (916 before the change) |
| `cargo test --test integration_tests` | 21 passed, 1 ignored |
| `cargo test --doc -- player:: items::` | 29 passed, with the three README snippets below |
| `cargo check --examples` | pass, no warnings |
| `cargo check --lib --no-default-features` | pass, no warnings |

The doctests ran before `cargo fmt` changed the layout of the new tests;
every other row is from a run on the formatted code.

The README is not compiled by the doctests of the crate. Its three new
snippets ("Death and respawn", both of "Drops made by the game") were
compiled and run once through a temporary `include_str!` that is not part of
this change.

## Tests that failed first

- `a_death_by_damage_brings_the_player_to_the_spawn_point_at_rest` failed on
  0.13.5: the player stayed at `(900, -70, 300)`.
- `a_fall_takes_its_damage_once` failed before its fix: health 12 where 16
  was expected.

The other 22 new tests were written with the code. To see them fail, the
code was broken in eight places in one run and restored: drops spawned at
the respawn point; slots not emptied; `DeathDropsConfig` ignored; one
`PlayerRespawned` per `PlayerDied`; the spawn point taken from `PlayerConfig`
first; health not restored by the respawn; velocity not zeroed; the drop
spawned at the origin. 15 tests failed, at least the intended one for each
break. Because the breaks were applied together, the run does not show
which test catches which break alone.

## Scenarios and tests

| Scenario | Test |
|---|---|
| Death by damage in free flight | `a_death_by_damage_brings_the_player_to_the_spawn_point_at_rest` |
| Death decided by the game | `a_death_sent_by_the_game_respawns_the_player` |
| Health set to zero by the game | `health_set_to_zero_by_the_game_respawns_the_player` |
| Respawn point moved at runtime | `a_respawn_goes_to_the_point_the_game_moved_at_runtime` |
| Death while paused | `a_death_while_paused_does_not_wait_for_the_menu` |
| Orientation kept | `a_respawn_keeps_where_the_player_was_looking` |
| Place of death | `a_death_reports_where_the_player_died` |
| Death by a fall; a lethal fall | `a_lethal_fall_reports_the_place_of_the_fall_and_respawns_once` |
| Two deaths in one frame | `two_deaths_in_one_frame_are_one_respawn_with_the_real_place` |
| A hard landing | `a_fall_takes_its_damage_once` |
| No player entity | `a_respawn_without_a_player_entity_moves_the_viewer`, `a_respawn_works_in_an_app_without_the_player_resources` |
| A drop made by the game | `spawn_dropped_item_puts_an_ordinary_drop_at_the_position` |
| Same as a voxel drop | `a_drop_made_by_the_game_is_the_same_as_the_drop_of_a_broken_voxel` |
| Collected like any other | `a_drop_made_by_the_game_is_collected_like_any_other` |
| Everything stays where the player died | `everything_the_player_carried_stays_where_it_died` |
| Nothing is collected back at once | `the_respawned_player_does_not_collect_its_drops_back` |
| Configured lifetime | `the_game_sets_how_long_the_drops_of_a_death_last` |
| Without the plugin | `without_the_plugin_a_death_does_not_touch_the_inventory` |

## Not checked

- Nothing was looked at in a window. No example kills the player, so the
  respawn and the drops of a death were not seen on screen; the drop visuals
  themselves are unchanged code.
- The lethal fall and the hard landing are tested with the three systems in
  a schedule of their own and a landing speed set by hand, not through a real
  fall on terrain.
- The system order of `PlayerPlugin` is exercised only through tests that
  need one frame to pass; no test fails if the order is removed and the
  scheduler happens to pick the same one.
- Damage resistance on fall damage has no test of its own.
- `cargo test --all-features`, the MSRV lane and Windows: left to CI.
