# Verify report — `single-voxel-mining`

Date: 2026-12-14. Branch `claude/issue-173-single-voxel-mining` from `origin/dev` 00c7896.

## Tests first

The new `App` tests were written before the behavior, with only the API
stubs (`MiningConfig::reach` unused, `AreaMiningPlugin` inserting an unused
resource). Failing then: `the_adapter_breaks_one_voxel_by_default`,
`reach_comes_from_the_mining_config`,
`area_mining_breaks_a_three_by_three_square_centered_on_the_voxel`,
`area_mining_follows_the_face_plane`, `area_mining_skips_unbreakable_voxels`,
`area_size_one_or_zero_breaks_one_voxel`, `switching_target_restarts_progress`
(the old 2×2 patch made extra holes) and
`progress_rises_to_one_on_the_break_frame` (a test bug: messages live two
frames; the test now reads them after each frame). After the implementation,
all pass.

## Commands

| Command | Result |
|---|---|
| `cargo fmt --check` | ok |
| `cargo clippy --all-features --all-targets -- -D warnings` | ok |
| `cargo clippy --no-default-features --all-targets -- -D warnings` | ok |
| `cargo doc --no-deps --all-features` | ok; one existing warning in `src/ui/hud.rs:1203`, not from this change |
| `cargo test --all-features --lib --tests` | 1073 lib + integration tests passed |
| `cargo test --no-default-features --lib --tests` | 773 lib + integration tests passed |
| `cargo test --doc world::mining -- --test-threads=1` | 8 passed |
| `cargo test --doc world::raycast -- --test-threads=1` | 3 passed |

No example source changed, so `scripts/check-examples.sh` was not run.

## Scenarios

| Scenario | Test (`src/interaction/mining.rs`) |
|---|---|
| One voxel by default | `the_adapter_breaks_one_voxel_by_default` |
| Reach comes from the configuration | `reach_comes_from_the_mining_config` |
| 2×2 area | `area_mining_breaks_a_two_by_two_square_toward_the_hit_quadrant` (both quadrants) |
| 3×3 area | `area_mining_breaks_a_three_by_three_square_centered_on_the_voxel`, `area_mining_follows_the_face_plane` (top face) |
| Neighbor above the tool level | `area_mining_respects_each_voxel_tool_level_and_drops` (with drops under `items`) |
| Unbreakable neighbor | `area_mining_skips_unbreakable_voxels` |
| Size 0 or 1 | `area_size_one_or_zero_breaks_one_voxel` |

The tests that copied the adapter's formulas were replaced by `App` tests of
the real system: `hardness_zero_is_unbreakable`,
`tool_speed_divides_the_break_time`, `progress_rises_to_one_on_the_break_frame`,
`switching_target_restarts_progress`, `releasing_the_button_stops_mining`.

## Looked at

`cargo run --example survival_terrain --features automation -- --automation
examples/automation/mouse_input.json` on an X11 display (run before the
rebase, when the example was still named `minetest`): `report.json` is
`ok: true`, 24 steps. `mouse-0-before.png`: the player looks straight down at
flat sand, F3 shows `Pos: (8, 17, 8)`. `mouse-1-after-left.png`: after 120
frames of the left button, a shaft **one voxel wide** under the crosshair,
`Pos: (8, 14, 8)` (three voxels deep). The verify report of
`automation-mouse-input` describes the same script digging a 2×2 shaft before
this change. No "before" screenshot was taken in a baseline worktree for this
run.

## Not checked

- `AreaMiningPlugin` in a window: no example adds it. The `App` tests cover it.
- Mining across a chunk border with an area: `break_voxel` is unchanged there,
  and no new test covers it.

## After the rebase onto #195 (2026-12-14)

The branch was rebased onto `claude/issue-195-input-ownership` (16 merged
PRs, among them #180 moving mining to `interaction`, #181 input bindings and
`InteractionCamera`, #208 the voxel edit path, #176 `PlayerInventory`, #177
neutral defaults, #183 the trimmed prelude). Both behaviors are kept: the
adapter reads `InputAction::Mine` from the `InteractionCamera`, edits through
`edit_voxel`, and breaks one voxel unless `AreaMiningPlugin` is added. Tests
put `InteractionCamera` on their camera; drop tests use `Cobblestone` /
`IronIngot` (the removed `DefaultItem` variants are gone).

| Command | Result |
|---|---|
| `cargo fmt --check` | ok |
| both clippy lanes with `-D warnings` | ok |
| `cargo doc --no-deps --all-features` | ok, no warnings |
| `scripts/check-examples.sh` | ok |
| `cargo test --all-features --lib --tests` | 1207 lib tests (19 in `interaction::mining`) and all integration tests passed |
| `cargo test --no-default-features --lib --tests` | 853 lib tests and all integration tests passed |
| `cargo test --doc interaction -- --test-threads=1` | 13 passed (all features), 11 (no default features) |
| `cargo test --all-features --doc raycast -- --test-threads=1` | 3 passed |

The window run above was not repeated after the rebase.
