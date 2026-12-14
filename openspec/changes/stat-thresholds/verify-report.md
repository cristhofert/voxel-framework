# Verify report — `stat-thresholds`

Date: 2026-12-13. Branch `claude/issue-198-stat-thresholds`, on `origin/dev`
00c7896.

| Command | Result |
|---|---|
| `cargo fmt --check` | OK |
| `cargo clippy --all-features --all-targets -- -D warnings` | OK (after replacing a `drain(..).collect()` in a test helper) |
| `cargo clippy --no-default-features --all-targets -- -D warnings` | OK |
| `cargo doc --no-deps --all-features` | OK (one existing warning in `src/ui/hud.rs`, not touched here) |
| `scripts/check-examples.sh` | OK |
| `cargo test --all-features` | 1079 lib + 21 + 186 integration passed (ignored tests are existing) |
| `cargo test --no-default-features --lib --tests` | 779 lib + 21 passed |
| `cargo test --doc stats -- --test-threads=1` | 1 passed |
| `cargo test --doc player -- --test-threads=1` | 12 passed (includes the new `PlayerRespawnSystems` example, `no_run`) |
| `cargo run --example stats_definitions` | Prints `oxygen 100 -> 98.5 crossings [Threshold(99.0) Down]` once per set, later drains with no crossings |

1079 = 1070 of the previous release line + 9 new tests.

The new tests were written first and did not compile (25 errors: missing
`threshold`, `StatCrossing`, `StatMark`, `StatDirection`, `crossings`,
`reached_min` / `reached_max` / `crossed_*`, `PlayerRespawnSystems`).

## Scenarios and tests

| Scenario | Test |
|---|---|
| Thresholds normalized | `stats::tests::thresholds_are_sorted_deduplicated_and_clamped` (also bounds set after thresholds) |
| Minimum reached once | `stats::tests::reaching_the_minimum_is_reported_once`; maximum: `reaching_the_maximum_is_reported`, `stat_helpers_emit_clamped_final_value` |
| Threshold crossed down and up | `stats::tests::a_threshold_is_reported_crossed_down_then_up`, `landing_on_a_threshold_crosses_it_and_leaving_it_does_not_again` |
| Several marks in one change | `stats::tests::several_marks_in_one_change_are_reported_in_order` |
| Component inserted after registration | `stats::tests::a_stat_set_inserted_on_an_entity_holds_the_registered_stats` |
| Stat registered after the set exists | `stats::tests::a_stat_registered_later_reaches_existing_stat_sets` (component and resource) |
| Death from a stat of the game | `player::tests::a_game_stat_at_its_minimum_kills_and_respawns_in_the_same_frame` |

## Not checked

- Nothing is drawn by this change, so no screenshot was taken.
- The downstream game that asked for it was not run against this branch.
- `StatChanged` still has no owner entity; a game with several stat sets
  reads the message right after its own writer (documented in the design).
