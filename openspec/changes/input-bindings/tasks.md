# Tasks

## Tests first

- [x] 1. Failing tests: `InputBindings` defaults and `pressed` / `just_pressed`; rebinding `Mine` to a key mines and the left button no longer does; two 3D cameras with the marker on one keep mining working; no marker, no mining; rebinding `Place`; rebinding a hotbar slot and the wheel switch; rebinding `MoveForward`; rebinding `Pause` with the pause menu; the player camera has the marker; crosshair target follows the marked camera.

## Core implementation

- [x] 2. `src/world/bindings.rs` and `src/world/interaction_camera.rs`; re-exports in `world` and the prelude.
- [x] 3. Mining, placement and crosshair target use `ActionInput` and `InteractionRay`.
- [x] 4. Player (movement, look, cursor), hotbar, pause menu, crafting toggle and debug overlay use `ActionInput`.

## Plugin wiring

- [x] 5. The plugins that add those systems initialize `InputBindings`; `spawn_player` inserts `InteractionCamera`; automation `camera_root` prefers the marked camera.

## Examples

- [x] 6. `survival_terrain` and `visual_check` read the camera through `InteractionCamera`.

## Docs

- [x] 7. README "Input bindings" section and camera note, AGENTS.md gotcha, CONTRACT.md §6 to Holds, rustdoc of the touched systems, `CHANGELOG.md`.

## Verify

- [x] 8. fmt, both clippy lanes, `cargo doc`, `scripts/check-examples.sh`, tests with all and with no default features, doctests of the touched modules; `basic_world` automation run to check mining still works with the player camera; `verify-report.md`.
