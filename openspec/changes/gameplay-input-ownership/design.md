# Design

## The window condition

```rust
// PlayerPlugin::build
app.configure_sets(
    Update,
    crate::world::GameplayInputSystems.run_if(player_input_active),
);
```

`player_input_active` is already public and is what look and movement check.
The player configures the set, as the pause menu does: `world` and `items` do
not learn about the player. Bevy combines every condition configured on a
set, so the pause menu's condition and a game's condition still apply.

Alternatives considered:

- The adapters check the window themselves. Rejected: it duplicates the rule
  in three systems and the game cannot see or change it.
- A new resource the game sets to say "my UI owns input". Rejected: the set
  already takes any condition of the game through `configure_sets`, which is
  the run condition the game controls.
- The game opts in with one line, no default. Rejected by the owner of the
  repository: the issue asks for the same condition as movement without
  hand-written systems.

Without a primary window the condition is true, so headless apps and the
existing adapter tests are unchanged. Automation windows are often unfocused;
the documented limit for movement now covers mining, placement and the hotbar
too.

The capture click: `player_cursor_system` (in `PlayerSystems`) captures on a
focused left press, and the set's condition is not ordered against it. The
press can count as mining in the same or the next frame. That is the
existing "capture click also mines" behavior #181 covers; this change does
not order the sets.

## Discarding progress

The set's condition is not visible to `MiningInputPlugin`, so the plugin
detects that its system did not run:

- a private resource `MiningInputRan(bool)`;
- a private system `mark_mining_input_ran` chained after
  `mining_input_system` inside the set, which sets it;
- a private system `discard_stalled_mining` in `Update`, outside the set and
  `.after(GameplayInputSystems)`, which calls `stop_mining` when the flag is
  false and clears the flag.

The signature of `mining_input_system` does not change (#173 and #181 touch
it). The discard runs in `Update`, before `update_mining_overlay`
(`PostUpdate`), so the crack disappears in the frame the input stops.
`stop_mining` sends no message, as when the button is released.
