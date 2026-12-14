# Verify report — `automation-mouse-input`

Date: 2026-12-11. Branch `claude/issue-188-automation-mouse`, on top of `dev`
at `4a71827`.

## Commands

| Command | Result |
|---|---|
| `cargo fmt --check` | OK |
| `cargo clippy --all-features --all-targets -- -D warnings` | OK |
| `cargo clippy --no-default-features -- -D warnings` | OK |
| `cargo check --all-targets` | OK |
| `scripts/check-examples.sh` | OK, 13 examples in 4 feature groups |
| `cargo test --lib --features automation automation::` | 35 passed (28 existing, 7 new), 0 failed |
| `cargo doc --no-deps --features automation` | OK; one warning that is already on `dev` (`src/ui/hud.rs:1203`, redundant link target), not from this change |

The test runs were filtered to the automation module; the whole suite runs in
CI.

## Scenarios and tests

| Scenario (delta) | Test in `src/automation/runtime.rs` |
|---|---|
| Mouse button input: Tap | `mouse_button_tap_is_pressed_for_one_frame` |
| Mouse button input: Hold | `mouse_button_press_holds_until_released` |
| Mouse button input: Unknown button | `unknown_mouse_button_fails_to_parse` |
| (every button name maps to its `MouseButton`) | `mouse_button_names` |
| Mouse wheel input: One message | `scroll_sends_one_line_message_for_the_primary_window` |
| Mouse wheel input: No window (and a non-finite amount) | `scroll_fails_without_a_primary_window_or_with_a_non_finite_amount` |
| Isolation: Nothing written without mouse steps | `no_mouse_input_without_mouse_steps` |

The tests were written first and failed to compile (`MouseWheel`,
`MouseScrollUnit`, `AutomationStep::Scroll` not found) before the
implementation.

## Looked at in a window

`cargo run --example minetest --features automation -- --automation
examples/automation/mouse_input.json`, from a fresh world (the saved
`worlds/minetest` of the worktree removed first), exit status 0,
`report.json` `ok: true`. The script puts the camera above the spawn, looking
down, and the "Looking at" label of the example (read from the saved
`ui_list` files) and the screenshots show:

| Step | Label | Screenshot |
|---|---|---|
| before | `Sand … Pos: (8, 17, 8)` | flat sand under the crosshair, hotbar slot 0 selected |
| `mouse_button left press`, 120 frames, `release` | `Sand … Pos: (8, 14, 8)` | a 2×2 shaft three voxels deep, "+1 Sand" notifications |
| `scroll` `y: -1` | — | hotbar slot 1 selected instead of slot 0 |
| `mouse_button right` (tap) | `Dirt … Pos: (8, 15, 8)` | a dirt block under the crosshair at the bottom of the shaft |

So the three framework input adapters (mining, hotbar, placement) react to
the new steps in a real app. The 2×2 shaft and the dirt placed from an empty
inventory are today's behavior of those adapters (#173, #174), not part of
this change.

The same steps were also sent one at a time through the remote `voxel.run`
method (`--automation-remote 15702`) with the same results. `wait_frames`
cannot be sent remotely, as documented.

## Not checked

- A second run of the script after the rebase on `dev` (only the clippy
  cleanup of #184 came in; `src/automation/` did not change).
- Systems that read `AccumulatedMouseScroll`: documented as not seeing
  automation scrolls; there is none in the framework.
- `back` / `forward` / `middle` buttons in a window: no framework system reads
  them; covered by `mouse_button_names` only.
- Windows and macOS.
