# Gameplay input stops while the pause menu is open

Issue #175, finding C2 of the 2026-12-11 audit. Verified at runtime on
2026-12-11 with `examples/automation/input_while_paused.json` in `minetest`
(steps from #188): with the pause menu open, a right click placed a block
behind the menu, the wheel and the `4` key changed the hotbar selection, and
holding the left button dug three voxels deep while "+1 Sand" notifications
appeared over the menu. With a real mouse, the click on "Resume" or
"Settings" is itself a left press, so using the menu mines or places.

Cause: `MiningInputPlugin`, `PlacementInputPlugin` and `HotbarPlugin` add
their `Update` systems with no run condition. The player systems already stop
while the menu is open (`gameplay_active` in `src/player/mod.rs`).

Scope:

- A public, always available system set, `GameplayInputSystems` (in
  `world`), that the three adapters put their systems in. A game can put its
  own gameplay input systems there too.
- `PauseMenuPlugin` runs that set only while `PauseMenuState` is `Playing`,
  and releases every mouse button when the state returns to `Playing`, so the
  click that pressed "Resume" does not keep mining once the menu is gone.
- The `world` module does not learn about the pause menu: the menu configures
  the set. No new dependency between modules.
- Out of scope: the click that captures the cursor after the menu closes also
  mines or places, as before (#181 covers input bindings); the crafting
  menu's toggle key; `AreaMiningPlugin` (#173) will join the set when it
  exists.

Affected modules: `src/world/` (new set, `mining.rs`, `placement.rs`),
`src/items/hotbar.rs`, `src/ui/pause_menu.rs`, `src/prelude.rs`. Docs:
README, `CHANGELOG.md`.

Consumer impact:

- Games with `PauseMenuPlugin` (also through `UiPlugin` / `VoxelPlugin`) and
  the input adapters: mining, placement and hotbar selection stop while the
  menu is open. That is the fix.
- Games without the pause menu: no change.
- Additive API: one new type. No persistence change.

## Migration

A game that relied on the adapters running while the menu is open (for
example a menu of its own drawn over `PauseMenuState::Paused` that still lets
the player dig) cannot remove the condition from the set; it adds its own
system for that input instead. A game with its own pause screen and no
`PauseMenuPlugin` can get the same behavior with
`app.configure_sets(Update, GameplayInputSystems.run_if(<its condition>))`.

Rollback: revert the PR.
