# Verify report — hud-conditional-style

Date: 2026-12-13. Branch `claude/issue-199-hud-value-style`, based on
`origin/dev` 00c7896.

## Commands

| Command | Result |
|---|---|
| `cargo test --lib conditional_style` before the implementation | did not compile: `HudStyleCondition`, `style_when`, `HudBindingKind::Style`, `HudDefinitionError::NonFiniteStyleThreshold` missing |
| `cargo test --lib conditional_style` after | 7 passed |
| `cargo fmt --check` | clean |
| `cargo clippy --all-features --all-targets -- -D warnings` | clean |
| `cargo clippy --no-default-features --all-targets -- -D warnings` | clean |
| `cargo doc --no-deps --all-features` (as CI) | builds, also with `RUSTDOCFLAGS="-D warnings"` after removing a redundant link target in the `VoxelHudPlugin` docs that predated this change |
| `cargo test --all-features` | lib 1077, integration 21 + 186 passed |
| `cargo test --no-default-features` | lib 777, integration 21 + 150 passed |
| `cargo test --doc hud -- --test-threads=1` | 1 passed (the `style_when` example) |
| `scripts/check-examples.sh` | every example checked with its required features |
| `cargo run --example hud` | runs; values as before, 4 definitions |

## Scenarios

| Scenario | Test |
|---|---|
| Warning color below a threshold | `a_ratio_rule_follows_the_value_with_the_same_entities`, `ratio_thresholds_split_below_and_at_least` |
| State set by the game | `a_flag_rule_follows_the_state_the_game_sets` |
| Several rules | `holding_rules_are_laid_over_the_base_in_declaration_order` |
| Missing condition value | `a_rule_without_its_value_keeps_the_base_style_and_reports_once` |
| Invalid rule | `invalid_rules_are_rejected_at_registration` |
| Snapshot and serialization | `rules_are_part_of_the_snapshot_and_of_serialization` |

## Looked at

A temporary example (not committed) with `DefaultPlugins`, `VoxelHudPlugin`
and the `automation` feature: a label, a numeric text and a bar in the
center, all bound to one reserve with `ratio_below("reserve", 0.2)` setting
the text and foreground colors, plus a text in the top-left with a `flag`
rule setting a yellow color and size 32. The reserve is 60 % until frame
60, 15 % until frame 120, then 60 % again; the flag is true in between.
Screenshots at frames 41, ~91 and ~151 (report `ok: true`):

- frame 41: white `RESERVE` and `60 %`, cyan bar filled to 60 %, white
  `flag` at the default size;
- frame ~91: `RESERVE`, `15 %` and the bar fill (15 %) in orange-red, the
  track and panels unchanged; `flag` yellow and larger, its panel grown to
  fit, nothing overlapping;
- frame ~151: identical to frame 41.

## Not checked

- Motion: a screenshot is one frame; that the switch happens in the same
  frame as the value change is covered by the ECS test, not by a picture.
- The game that asked for this was not run against the branch.
