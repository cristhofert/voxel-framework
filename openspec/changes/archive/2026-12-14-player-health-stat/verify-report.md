# Verify report — `player-health-stat`

Date: 2026-12-13. Branch `claude/issue-179-health`, on top of step 4
(`claude/issue-179-placement`, PR #206).

| Command | Result |
|---|---|
| `cargo fmt --check` | OK |
| `cargo clippy --all-features --all-targets -- -D warnings` | OK |
| `cargo clippy --no-default-features --all-targets -- -D warnings` | OK |
| `cargo doc --no-deps --all-features` | OK (one existing warning in `src/ui/hud.rs`) |
| `scripts/check-examples.sh` | OK |
| `cargo test --all-features --lib --tests` | 1070 + 21 passed (1 ignored, existing) |
| `cargo test --no-default-features --lib --tests` | 770 + 21 passed |
| `cargo test --doc --all-features items / content / player / mobs -- --test-threads=1` | 17 / 4 / 11 / 5 passed |

1070 = 1078 of step 4, minus the 12 tests of the removed `player::effects`,
minus the old resistance test, plus 5 new tests. After this run the
`minetest` HUD sorts its rows; `cargo clippy --example minetest
--all-features -- -D warnings` passed after that change.

## Scenarios and tests

| Scenario | Test |
|---|---|
| Health is a stat: Default health | `player::tests::the_player_has_a_default_health_stat_of_twenty` |
| Health is a stat: Health defined by the game | `player::tests::a_health_stat_defined_by_the_game_is_kept`; the id: `the_health_stat_id_comes_from_the_config` |
| Damage and death: Damage taken halved | `player::tests::damage_taken_scales_fall_damage` (also checks `StatChanged`) |
| The replaced death and respawn scenarios | the existing `player::tests` death, respawn, fall and hand-composed tests, now reading the stat and `PlayerSpawnPoint` |
| The game owns effects: Faster mining | `world::mining::tests::the_held_tool_comes_from_the_item_registry` (multiplier part) |
| Mobs hurt through damage messages | `mobs::tests::a_mob_attack_sends_player_damage` |

The new and rewritten tests were written first and did not compile (8
errors: missing `PlayerSpawnPoint`, `PlayerModifiers`, `health_stat`,
`fall_safe_speed`).

## Looked at in a window

`minetest --features automation`, fresh world, a script that presses F5
(speed), F7 (poison) and P (haste) and lists the UI three frames later: exit
0, `ok: true`. The effects HUD shows three rows, "H 29s", "S 8s", "P 6s",
with their colors, built from `EffectRegistry` / `ActiveEffectSet`. With a
60-frame wait only haste was left: under automation the frames are long, so
speed (10 s) and poison (8 s) had expired, as expected.

## Not checked

- Regeneration and poison changing the health in a window: no HUD shows
  the health in `minetest`; the arithmetic is example code.
- Movement under the speed and jump multipliers in a window.
