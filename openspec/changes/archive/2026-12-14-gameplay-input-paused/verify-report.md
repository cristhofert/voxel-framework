# Verify report — `gameplay-input-paused`

Date: 2026-12-12. Branch `claude/issue-175-input-while-paused`, on top of
`dev` at `145d50d`.

## Commands

| Command | Result |
|---|---|
| `cargo fmt --check` | OK |
| `cargo clippy --all-features --all-targets -- -D warnings` | OK |
| `cargo clippy --no-default-features -- -D warnings` | OK |
| `cargo check --all-targets` | OK |
| `scripts/check-examples.sh` | OK |
| `cargo test --lib --all-features` | 1065 passed, 0 failed |
| `cargo test --lib --no-default-features` | 776 passed, 0 failed |
| `cargo test --doc --all-features GameplayInputSystems -- --test-threads=1` | 1 passed (the example on the set) |

The whole doctest suite was not run locally; it runs in CI.

## Scenarios and tests

All in `src/ui/pause_menu.rs`, module `gameplay_input_tests` (feature
`items`), with the real adapter plugins, a wall of dirt and a camera:

| Scenario (delta) | Test |
|---|---|
| Gameplay input set: No pause menu | `without_the_pause_menu_the_adapters_run` |
| Gameplay input set: Condition of the game | `a_game_condition_on_the_set_stops_the_adapters` |
| Menu open (`Paused` and `Settings`) and Back to playing | `menu_open_ignores_keys_wheel_and_placement_until_playing_again` |
| Button held through Resume | `button_held_through_resume_breaks_nothing_until_pressed_again` |

The tests were written first and did not compile (`GameplayInputSystems`,
`configure_gameplay_input` missing). After the implementation, two
mutations were checked: with the set's condition replaced by `|| true` and
the button reset removed, the menu test and the held-button test fail; with
only the reset removed, the held-button test fails.

## Looked at in a window

`cargo run --example minetest --features automation -- --automation
examples/automation/input_while_paused.json`, fresh world each time. The
script looks down at the sand at the spawn, opens the menu, taps the right
button, turns the wheel, presses `4`, resumes, opens the menu again, holds
the left button for 120 frames, and resumes.

| | Before (`dev` `145d50d`) | After (this branch) |
|---|---|---|
| Right tap behind the menu | grass block placed at (8, 18, 8) | nothing placed, label stays `Sand (8, 17, 8)` |
| Wheel behind the menu | hotbar slot 0 → 1 | stays on slot 0 |
| `4` behind the menu | slot → 3 | stays on slot 0 |
| Left held 120 frames behind the menu | shaft down to y = 14, "+1 Sand" over the menu | nothing broken, no notification |

The "after" run needed a local, uncommitted change to the example (see
below). The world of the screenshots is the same; a passive mob walked into
view, which is unrelated.

## Found on the way, not part of this change

`minetest` panics at startup in `assemble_texture_array` ("Pixel data, size
and format have to match", 1024 vs 0) in some runs, on `dev` too: 2 of 3
runs of the same script on a detached `dev` worktree panicked. The layer 0
placeholder of the texture array is created with
`RenderAssetUsages::RENDER_WORLD`, so Bevy takes its CPU data at the first
extraction (`GpuImage::take_gpu_data`); the system reads that data later,
when the PNG textures have loaded, and finds `None` unless the PNGs loaded
before the first extraction. For the "after" run the placeholder was set to
`RenderAssetUsages::default()` locally and then reverted. `basic_world` uses
the same pattern (`examples/basic_world.rs:310`). To be fixed separately.

## Not checked

- A real mouse click on "Resume" (the automation `ui_activate` step writes
  `Interaction` directly and the test covers the held button).
- Systems of a game that put themselves in `GameplayInputSystems`: covered by
  the set's condition test only.
- Windows and macOS.
