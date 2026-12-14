# Input bindings and an explicit interaction camera

Issue #181, finding I3 of the 2026-12-11 audit. `CONTRACT.md` §6: "The
framework has one set of actions with default bindings, and a game rebinds
them through one resource. The interaction camera is explicit." Status
before this change: **Pending (#181)**.

## Problem

- Every built-in input system names its keys and buttons: movement, jump,
  sprint, crouch, roll and cursor capture in `src/player/mod.rs`; digits 1–9
  in `src/items/hotbar.rs`; `Escape` in `src/ui/pause_menu.rs` and
  `src/crafting/mod.rs`; `C` in `src/crafting/mod.rs`; `F3` in `src/ui/mod.rs`;
  left and right mouse buttons in mining and placement. A game that wants
  other keys must replace these plugins with its own systems.
- Mining, placement and the crosshair target take the camera with
  `Query<&GlobalTransform, With<Camera3d>>::single()`. A second 3D camera (a
  minimap, a portrait, a render-to-texture view) makes `single()` fail and
  silently disables all three.

## Scope

- A public `InputAction` enum (every action the built-in systems read) and an
  `InputBindings` resource mapping each action to keys and mouse buttons,
  with today's keys as defaults. Every built-in input system reads it.
- `ActionInput`, a `SystemParam` with `pressed` / `just_pressed` by action,
  that the built-in systems use and a game may use in its own systems.
- An `InteractionCamera` marker component. Mining, placement and the
  crosshair target raycast from the camera that has it, and from no other.
  `PlayerPlugin` puts it on its camera. Decided by the owner on 2026-12-13:
  strict, no fallback to "the only `Camera3d`"; when 3D cameras exist but
  none carries the marker, each of those systems logs one warning
  (`tracing::warn!`, as the crate logs since #182).
- The automation `camera_teleport` / `camera_look_at` steps move the
  interaction camera when there is one, so they keep working with a second
  camera.

Out of scope:

- Gamepad buttons and analog sticks (decided by the owner on 2026-12-13:
  keyboard and mouse only; `InputBinding` is `#[non_exhaustive]` so a gamepad
  variant can be added later without breaking games).
- A settings-screen entry for rebinding, and saving bindings to disk.
- Mouse look: the mouse motion axis is not a button and stays as it is.
- The wheel is not a button either: it keeps selecting the hotbar slot, and
  `InputBindings::scroll_wheel_selects_hotbar` turns that off.
- Gating gameplay input by input ownership (#195).
- The pause menu's field-of-view setting, which applies to every `Camera3d`.

## Affected modules

`src/world/` (new `bindings.rs` and `interaction_camera.rs`, `mining.rs`,
`placement.rs`, `mod.rs`), `src/player/mod.rs`, `src/items/hotbar.rs`,
`src/ui/pause_menu.rs`, `src/ui/mod.rs`, `src/ui/crosshair.rs`,
`src/crafting/mod.rs`, `src/automation/runtime.rs`, `src/prelude.rs`.
Examples `survival_terrain` and `visual_check` read the interaction camera. Docs:
README, AGENTS.md, CONTRACT.md, CHANGELOG.md.

## Consumer impact

- Games with `PlayerPlugin`: nothing to do; default bindings are today's
  keys. They can now rebind with `ResMut<InputBindings>`.
- **Breaking**: a game that spawns its own 3D camera and uses
  `MiningInputPlugin`, `PlacementInputPlugin`, `CrosshairTargetPlugin` or the
  `mining_input_system` / `placement_input_system` /
  `crosshair_target_system` systems must add `InteractionCamera` to that
  camera. Without it, the systems do nothing and log a warning once.
- No persistence change. No feature change. Released in 0.15.0.

## Rollback

Revert the pull request. No saved data depends on it.
