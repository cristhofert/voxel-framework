# Verify report — `gameplay-input-ownership`

Issue #195. Branch `claude/issue-195-input-ownership`, from `dev` `00c7896`.

## Checks

| Check | Result |
|---|---|
| `cargo fmt --check` | ok |
| `cargo clippy --all-features --all-targets -- -D warnings` | ok |
| `cargo clippy --no-default-features --all-targets -- -D warnings` | ok |
| `cargo doc --no-deps --all-features` | ok; one warning in `src/ui/hud.rs:1203` that predates this change |
| `cargo test --all-features --lib --tests` | 1073 lib tests passed (21 + 1 ignored in `tests/`) |
| `cargo test --no-default-features --lib --tests` | 771 lib tests passed |
| Doctests `world::input`, `world::mining`, `player::` | 1, 7, 8 passed |

Examples were not changed, so `scripts/check-examples.sh` was not run; clippy
`--all-targets` compiled them in both lanes.

## Scenarios and tests

| Scenario | Test |
|---|---|
| Player: Cursor free, Cursor captured, No primary window (plus unfocused window) | `player::tests::gameplay_input_runs_only_while_the_window_owns_input` |
| UI: Condition becomes false while mining; Mining resumes from zero | `ui::pause_menu::gameplay_input_tests::half_done_mining_is_discarded_while_the_set_does_not_run` |
| UI: same, with the pause menu opening | `ui::pause_menu::gameplay_input_tests::half_done_mining_is_discarded_when_the_menu_opens` |

The two mining tests were written first and failed with
`left: (true, 0.2), right: (false, 0.0)` (progress kept). The player test was
checked by mutation: with the set's condition replaced by `|| true` it fails.
The tests of #191 (pause menu gating, button held through Resume, game
condition, no pause menu) still pass unchanged.

## Looked at in a window

`cargo run --example survival_terrain --features automation -- --automation
examples/automation/mouse_input.json` (window started by the script, not
focused, so `player_input_active` is false). Report `ok: true`, 272 frames.

- `mouse-0-before` and `mouse-1-after-left` (left button held 120 frames on
  the sand below the camera) are identical: label `Sand (8, 17, 8)`, no
  shaft, no pickup notification. Before this change, the same script dug
  through that sand (#188).
- `mouse-3-after-right` (after a wheel notch and a right tap): hotbar slot 0
  still selected, no placed block, no notification.

So in a real app the adapters do nothing while the window does not own input.

Not checked in a window: the positive path (focused window with captured
cursor mines, scrolls and places) and the crack of `MiningOverlayPlugin`
disappearing on focus loss; `survival_terrain` (then named `minetest`) has no overlay and `visual_check`
has no `MiningInputPlugin`. Both are covered by the headless tests above.
