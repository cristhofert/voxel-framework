# Input Specification

## Purpose

Define the actions the built-in systems read, their bindings, and the camera
used for interaction (`src/world/bindings.rs`,
`src/world/interaction_camera.rs` and `src/world/input.rs`).

Source of truth: this file. Last updated by archive of `input-bindings` on 2026-12-14.

## Requirements

### Requirement: Actions and default bindings
The framework MUST provide, with every feature combination, an `InputAction`
enum and an `InputBindings` resource that maps each action to zero or more
keys or mouse buttons. `InputBindings::default()` MUST bind:

| Action | Default |
|---|---|
| `MoveForward` / `MoveBackward` / `MoveLeft` / `MoveRight` | `W` / `S` / `A` / `D` |
| `Jump` (walking) and `Ascend` (flight) | `Space` |
| `Descend` (flight) and `Sprint` (walking) | `ShiftLeft`, `ShiftRight` |
| `Crouch` | `ControlLeft`, `ControlRight` |
| `RollLeft` / `RollRight` | `Q` / `E` |
| `Mine` | left mouse button |
| `Place` | right mouse button |
| `HotbarSlot(n)`, `n` in 0..9 | `Digit1` … `Digit9` |
| `HotbarNext` / `HotbarPrevious` | nothing |
| `Pause` | `Escape` |
| `CaptureCursor` | left mouse button |
| `ToggleCrafting` | `C` |
| `ToggleDebugOverlay` | `F3` |

An action MUST count as pressed when any of its bindings is pressed, and as
just pressed when any of them was just pressed. `scroll_wheel_selects_hotbar`
MUST default to `true`.

#### Scenario: Defaults unchanged
- GIVEN a game that does not touch `InputBindings`
- WHEN the player presses the keys and buttons listed above
- THEN the built-in systems MUST behave as before this change

### Requirement: Built-in systems read the bindings
Every built-in system that reads a key or mouse button for an action listed
above MUST read it through `InputBindings`: the player's movement, look and
cursor systems, the hotbar, mining and placement adapters, the pause menu,
the crafting menu toggle and the debug overlay. When the resource is
missing, the systems MUST use the defaults. The plugins that add these
systems MUST initialize the resource.

#### Scenario: Rebinding mining
- GIVEN `InputBindings` with `Mine` bound only to `KeyF`
- WHEN `KeyF` is held at a voxel long enough to break it
- THEN the voxel MUST be broken
- AND holding the left mouse button MUST NOT break a voxel

#### Scenario: Rebinding a hotbar slot
- GIVEN `HotbarSlot(2)` bound only to `KeyZ`
- WHEN `KeyZ` is pressed
- THEN slot 2 MUST be selected
- AND pressing `Digit3` MUST NOT change the selection

#### Scenario: Rebinding movement
- GIVEN `MoveForward` bound only to `ArrowUp`
- WHEN `ArrowUp` is held
- THEN the player MUST move forward
- AND holding `W` MUST NOT move the player

#### Scenario: Rebinding pause
- GIVEN `PauseMenuPlugin` and `Pause` bound only to `KeyP`
- WHEN `KeyP` is pressed while playing
- THEN the pause menu MUST open
- AND pressing `Escape` MUST NOT open it

#### Scenario: Wheel off
- GIVEN `scroll_wheel_selects_hotbar` set to `false`
- WHEN the wheel turns
- THEN the hotbar selection MUST NOT change

### Requirement: Explicit interaction camera
The framework MUST provide an `InteractionCamera` marker component.
`mining_input_system`, `placement_input_system` and
`crosshair_target_system` MUST raycast from the `GlobalTransform` of the one
entity with `InteractionCamera`, whatever other cameras exist. With no such
entity, or with more than one, they MUST do nothing (the crosshair target is
`Idle`). When at least one `Camera3d` exists and no entity has
`InteractionCamera`, each of these systems SHOULD log one warning naming the
marker. `PlayerPlugin` MUST insert `InteractionCamera` on the camera it
spawns.

#### Scenario: Two 3D cameras
- GIVEN two `Camera3d` entities, one with `InteractionCamera` aimed at a voxel and one without it aimed elsewhere
- WHEN `Mine` is held long enough to break a voxel
- THEN the voxel in front of the marked camera MUST be broken

#### Scenario: No marker
- GIVEN one `Camera3d` without `InteractionCamera`, aimed at a voxel
- WHEN `Mine` is held long enough to break a voxel
- THEN no voxel MUST be broken

#### Scenario: Player camera
- GIVEN `PlayerPlugin` has spawned its player
- THEN the player camera MUST have `InteractionCamera`
