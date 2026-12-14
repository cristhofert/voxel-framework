# Design

## Where it lives

Two new files in `src/world/`, no feature gate, re-exported from `world`
and the prelude:

- `bindings.rs`: `InputAction`, `InputBinding`, `InputBindings`,
  `ActionInput`.
- `interaction_camera.rs`: `InteractionCamera`, `InteractionRay`.

`world` already holds `GameplayInputSystems` (`world/input.rs`); the player,
items, ui and crafting modules already depend on `world`, so no new
dependency between modules appears. They are separate files from
`input.rs` because #195 changes that file at the same time.

## Types

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum InputAction {
    MoveForward, MoveBackward, MoveLeft, MoveRight,
    Jump, Ascend, Descend, Sprint, Crouch, RollLeft, RollRight,
    Mine, Place, HotbarSlot(u8), HotbarNext, HotbarPrevious,
    Pause, CaptureCursor, ToggleCrafting, ToggleDebugOverlay,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum InputBinding { Key(KeyCode), Mouse(MouseButton) }

#[derive(Resource, Debug, Clone, PartialEq)]
pub struct InputBindings {
    bindings: HashMap<InputAction, Vec<InputBinding>>,
    pub scroll_wheel_selects_hotbar: bool,
}
```

`InputBindings` methods: `get(action) -> &[InputBinding]`,
`set(action, impl IntoIterator<Item = impl Into<InputBinding>>)` (replaces),
`add(action, impl Into<InputBinding>)`, `clear(action)`,
`pressed(action, keys, mouse)`, `just_pressed(action, keys, mouse)`.
`From<KeyCode>` and `From<MouseButton>` for `InputBinding`.

Both enums are `#[non_exhaustive]` so new actions (a future built-in system)
and a gamepad binding can be added in a minor release.

Separate actions share a default key where the meaning differs by mode
(`Jump` / `Ascend`, `Sprint` / `Descend`) and where two systems use the same
button for different things (`Mine` / `CaptureCursor`): a game can rebind one
without the other.

`HotbarSlot(u8)` instead of nine variants keeps the enum short; indices 9 and
above are accepted but no built-in system reads them (the hotbar reads 0..9,
the slots it has).

`HotbarNext` / `HotbarPrevious` have no default binding: the wheel already
does it. The wheel is an axis, not a button, so it is not an
`InputBinding`; `scroll_wheel_selects_hotbar` turns it off.

## `ActionInput`

```rust
#[derive(SystemParam)]
pub struct ActionInput<'w> {
    bindings: Option<Res<'w, InputBindings>>,
    keys: Option<Res<'w, ButtonInput<KeyCode>>>,
    mouse: Option<Res<'w, ButtonInput<MouseButton>>>,
}
```

with `pressed(action)`, `just_pressed(action)` and `bindings()`. A missing
resource falls back to `InputBindings::default()` (a `LazyLock` static) and
missing input resources count as nothing pressed. The systems previously
required `Res<ButtonInput<_>>`; they now also run without it, which only
matters in hand-built test apps.

The plugins that add the built-in input systems (`PlayerPlugin`,
`HotbarPlugin`, `MiningInputPlugin`, `PlacementInputPlugin`,
`PauseMenuPlugin`, `UiPlugin` for the debug overlay, the crafting UI plugin)
call `init_resource::<InputBindings>()`, so a game finds it with
`ResMut<InputBindings>` without inserting it. `init_resource` keeps a value
the game inserted before or after.

## Interaction camera

```rust
#[derive(Component, Debug, Clone, Copy, Default)]
pub struct InteractionCamera;

#[derive(SystemParam)]
pub struct InteractionRay<'w, 's> {
    marked: Query<'w, 's, &'static GlobalTransform, With<InteractionCamera>>,
    cameras: Query<'w, 's, (), With<Camera3d>>,
    warned: Local<'s, bool>,
}
impl InteractionRay<'_, '_> {
    pub fn ray(&mut self) -> Option<(Vec3, Vec3)>; // origin, forward
}
```

`ray()` returns `None` unless exactly one entity has the marker. When none
has it and a `Camera3d` exists, it logs one warning with `tracing::warn!` per system (the `Local`)
naming `InteractionCamera`. No warning while no 3D camera exists at all, so
the frames before the player spawns stay quiet. The marker does not require
`Camera3d`: a game may put it on any entity whose transform is the eye.

Decision (owner, 2026-12-13): strict. Falling back to "the only
`Camera3d`" would keep games with their own camera working unchanged, but
the rule would remain implicit and a second camera would still disable
interaction silently in exactly the case the issue describes.

`spawn_player` inserts `InteractionCamera` with `Camera3d`.

Automation: `camera_root` takes the entity with `InteractionCamera` first,
then any `Camera3d` as before, so scripts work with a second camera.

## System order

No change. No system is added, removed or moved between sets; only their
parameters change.
