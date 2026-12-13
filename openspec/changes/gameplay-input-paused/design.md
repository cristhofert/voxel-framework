# Design

## A set, configured by the menu

```rust
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct GameplayInputSystems;
```

It lives in `src/world/input.rs`, with no feature gate, and is re-exported
from `world` and the prelude. The name follows Bevy 0.18 (`InputSystems`,
`UiSystems`).

- `MiningInputPlugin`: `(hotbar_to_tool_system, mining_input_system).chain().in_set(GameplayInputSystems)`.
- `PlacementInputPlugin`: `placement_input_system.in_set(GameplayInputSystems)`.
  Its placement cooldown also stops while paused; it is a few hundred
  milliseconds and resumes where it was.
- `HotbarPlugin`: `hotbar_input_system.in_set(GameplayInputSystems)`.
- `PauseMenuPlugin`: `configure_sets(Update, GameplayInputSystems.run_if(in_state(PauseMenuState::Playing)))`.

Alternatives considered:

- Gate each adapter with a `gameplay_active`-style condition that reads
  `Option<Res<State<PauseMenuState>>>`, as the player does. It works, but it
  makes `world` and `items` depend on `ui` (one more of the cycles #180 is
  about), and a game with its own pause screen has no way to stop the
  adapters.
- `player_input_active` (window focused and cursor captured). Rejected: it
  depends on window focus, which automated runs do not always have, and
  hotbar keys would stop whenever the cursor is free.

## The press that closes the menu

The "Resume" button acts on `Interaction::Pressed`, so the left button is
still held when the state becomes `Playing` one frame later; the user lets go
some frames after. `mining_input_system` reads `pressed`, so it would mine
for those frames, or for as long as the user keeps holding. On
`OnEnter(PauseMenuState::Playing)` the menu calls
`ButtonInput<MouseButton>::reset_all()` (when the resource exists). A reset
button stays released until a new press arrives, so the later physical
release is a no-op and the next click starts mining. `OnEnter(Playing)` also
runs once at startup, where it does nothing useful and nothing harmful.

`placement_input_system` reads `just_pressed`, which lasts one frame, so the
right button is already safe; the reset covers it anyway.

## Wheel messages while paused

`hotbar_input_system` does not run, so its `MessageReader<MouseWheel>` does
not advance. Bevy keeps messages for two updates; after that they are gone
and the reader skips them. A scroll in the last frame before the menu closes
could still be read once on resume. That is one wheel notch in a one-frame
window, left as is.
