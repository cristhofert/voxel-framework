# Verify report

## Commands (2026-12-13/14, local, shared target dir, sources touched before each run)

- `cargo test --all-features --lib --tests`: 1086 + 21 passed.
- `cargo test --no-default-features --lib --tests`: 781 + 21 passed.
- `cargo clippy --all-features --all-targets -- -D warnings`: clean.
- `cargo clippy --no-default-features --all-targets -- -D warnings`: clean.
- `cargo check --lib --all-features` and `--no-default-features`: clean (this caught a
  `warn!` that only compiled with dev-dependencies; the crate has no `bevy_log`).
- `cargo doc --no-deps --all-features`: one warning, pre-existing in `src/ui/hud.rs:1203`.
- Doctests `world::bindings`, `world::interaction_camera`, `world::mining`,
  `world::placement`, `items::hotbar`, `ui::crosshair`, `player` (`--test-threads=1`): pass.
- `scripts/check-examples.sh`: pass.
- `cargo fmt --check`: clean.

## Scenarios → tests

- Defaults unchanged: `world::bindings::tests::defaults_match_the_keys_used_before`, plus
  every existing input test still passing.
- Rebinding mining: `world::mining::tests::rebinding_mine_changes_what_mines`.
- Rebinding placement: `world::placement::held_item_tests::rebinding_place_changes_what_places`.
- Rebinding a hotbar slot: `items::hotbar::tests::rebinding_a_slot_changes_what_selects_it`.
- Wheel off, next/previous: `items::hotbar::tests::next_and_previous_actions_and_the_wheel_switch`.
- Rebinding movement: `player::tests::rebinding_movement_changes_what_moves_the_player`.
- Rebinding pause: `ui::pause_menu::tests::rebinding_pause_changes_what_opens_and_closes_the_menu`.
- Two 3D cameras / no marker: `world::mining::tests::mining_looks_through_the_marked_camera_only`,
  `world::placement::held_item_tests::placement_needs_the_interaction_camera`,
  `ui::crosshair::tests::target_follows_the_interaction_camera_only`,
  `world::interaction_camera::tests::*`.
- Player camera: `player::tests::the_player_camera_is_the_interaction_camera`.
- Automation camera steps: `automation::runtime::tests::camera_commands_move_the_interaction_camera_first`.

The new tests were run before the implementation and failed (8 of 12; the two mining
tests had already been implemented when first compiled).

## Runtime

`cargo run --example survival_terrain --features automation -- --automation examples/automation/mouse_input.json`:
`report.json` ok, all 24 steps; after holding the left button the UI list shows "+1 Sand"
notifications (mining through the player's interaction camera with the default `Mine`
binding). No `InteractionCamera` warning in the log.

Screenshots looked at:

- `mouse-0-before.png`: sand floor seen from above, crosshair centered, the example's
  block-info panel (which now reads the camera through `InteractionCamera`) shows
  "Looking at: Sand", hotbar slot 1 selected.
- `mouse-1-after-left.png`: after holding the left button, a shaft is dug where the
  crosshair points (patch mining, as on `dev`), "+1 Sand" notifications at the top right,
  block info still updates (`Pos: (8, 14, 8)`).
- `mouse-3-after-right.png`: after one wheel step the second hotbar slot is highlighted,
  and the right click placed a dirt block at the crosshair inside the shaft; block info
  reads "Looking at: Dirt". Nothing overlaps or is misaligned in the HUD.

## Not checked

- No real keyboard/mouse session; rebinding was verified only by tests.
- Crafting toggle and debug overlay rebinding have no dedicated test (same `ActionInput` path).
- MSRV 1.89 lane not run locally (it passed in CI on the PR).
