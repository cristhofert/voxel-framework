# Gameplay input stops when the window does not own input

Issue #195. The pause part of the issue was done in #191
(`gameplay-input-paused`): `GameplayInputSystems` holds the `Update` systems of
`MiningInputPlugin`, `PlacementInputPlugin` and `HotbarPlugin`, and
`PauseMenuPlugin` runs the set only while `PauseMenuState` is `Playing`. Two
parts remain:

1. **Input ownership.** Player look and movement already ignore input unless
   the primary window is focused and the cursor is captured
   (`player_input_active`). The adapters do not: with the cursor free (before
   the first click, after Escape without the pause menu, after focus loss) the
   wheel and the number keys change the hotbar and a held left button keeps
   mining. A game that wants the same rule as movement today wires the adapter
   systems by hand, against their documentation, and orders them after an
   internal system.
2. **Half-done mining.** When the set stops running, `MiningState` keeps its
   target and progress. The mining overlay keeps drawing the crack, and the
   next press on the same voxel continues where it stopped. The game adds its
   own system that calls `stop_mining` while gated.

Scope:

- `PlayerPlugin` configures `GameplayInputSystems.run_if(player_input_active)`:
  the adapters stop under the same window condition as movement. Without a
  primary window the condition is true, as for movement (headless apps and
  tests).
- `MiningInputPlugin` discards the mining progress (`stop_mining`) in any
  frame where its mining system did not run, whatever condition stopped the
  set: the pause menu, the window, or a condition of the game.
- Out of scope: the click that captures the cursor also counts as a mining
  press (#181, input bindings); `AreaMiningPlugin` (#173) joins the set when it
  exists; the order between `PlayerSystems` and `GameplayInputSystems`.

Affected modules: `src/player/mod.rs`, `src/world/mining.rs`,
`src/world/input.rs` (docs). Docs: README, `docs/automation.md`,
`CHANGELOG.md`.

Consumer impact:

- Games with `PlayerPlugin` and the input adapters: mining, placement and
  hotbar selection stop while the cursor is free or the window is unfocused.
  That is the fix, and it is a behavior change (0.15.0).
- Games with `MiningInputPlugin`: partial progress is discarded whenever the
  set does not run, instead of being kept.
- Games without `PlayerPlugin`: no window condition is added; they can add
  `GameplayInputSystems.run_if(player_input_active)` themselves.
- Automation scripts that mine, place or scroll the hotbar in an app with
  `PlayerPlugin` need a focused window with a captured cursor, as movement
  already does. `examples/automation/mouse_input.json` and the "back to
  playing" part of `input_while_paused.json` are affected.
- No new type. No persistence change.

## Migration

A game that wires `hotbar_to_tool_system` and `mining_input_system` by hand
with `player_input_active` and a stop-mining system can add
`MiningInputPlugin` and delete them. A game that needs the adapters while the
cursor is free (for example a cursor-driven building mode) cannot remove the
condition from the set; it adds its own input systems for that mode, outside
`GameplayInputSystems`.

Rollback: revert the PR.
