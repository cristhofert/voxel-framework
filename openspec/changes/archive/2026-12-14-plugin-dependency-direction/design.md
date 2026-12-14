# Design — plugin dependency direction

## Pause state

```text
PauseState (Engine, crate::pause)      PauseMenuState (Default Impl., crate::ui)
  Playing ──Escape──► Paused ─────────► exists only while Paused
     ▲                  │                 Main ◄──Back── Settings
     └──Resume/Escape───┘                 Main ──Settings btn──►
```

- `PauseState` is a plain `States` enum, so a game with its own pause
  screen (or an inventory) sets it directly. `PauseMenuState` is a
  `SubStates` with `#[source(PauseState = PauseState::Paused)]`; Bevy
  creates it with `Main` when the pause starts and removes it when the game
  resumes, so the menu never has to keep the two in step.
- `PausePlugin` owns what is about pausing in general: the state, the run
  condition `in_state(PauseState::Playing)` on `GameplayInputSystems`, and
  `release_mouse_buttons` on `OnEnter(PauseState::Playing)`. These moved
  from `PauseMenuPlugin` (`configure_gameplay_input`). `PauseMenuPlugin` adds
  `PausePlugin` with `is_plugin_added` so a game may add both.
- Schedule: the menu systems move from `OnEnter/OnExit(PauseMenuState::Paused)`
  to `OnEnter/OnExit(PauseMenuState::Main)`; `release_cursor` runs on
  `OnEnter(PauseState::Paused)`; `toggle_pause` runs in
  `PauseState::Playing`, `escape_to_resume` and `handle_pause_buttons` in
  `PauseMenuState::Main`. Bevy runs parent-state transitions before
  sub-state ones in `StateTransition`, so `OnEnter(Main)` sees the new
  `PauseState`. Resume sets `NextState<PauseState>`; the sub-state is removed
  in the same `StateTransition` run and `OnExit(Main)` despawns the menu.
- Who owns Escape: `player_cursor_system` leaves Escape alone whenever
  `PauseState` exists, as it did for `PauseMenuState`. Since no bundle adds
  `PausePlugin`, the state still exists only when a pause owner (the menu or
  the game) is installed. A game that adds `PausePlugin` handles Escape
  itself. Documented on `PausePlugin` and `player_cursor_system`.
- The module is top-level (`crate::pause`) and depends only on `world`
  (`GameplayInputSystems`).

## Save request

`SaveSettingsRequest` moves verbatim to `src/settings.rs`. The pause menu
imports it from there; `ui` keeps no re-export (a re-export would keep the
`settings → ui` edge pointing the wrong way for readers, and the prelude
still exports the name). Mechanical move to limit conflicts with #196.

## World clock

`src/world/clock.rs`: `WorldClock { time_of_day, day_length_secs }`,
`WorldClockPlugin` (Engine) with `advance_world_clock` in `Update` (the
`advance_time_of_day` helper moves there). `src/lighting/daycycle.rs` is the
old `world/daycycle.rs` minus the clock fields: `advance_day_cycle` reads
`Res<WorldClock>` and runs after `advance_world_clock` so the sun matches the
clock in the same frame. `DayCyclePlugin` is still Default Implementation.
`DayCycleConfig` keeps only light parameters; its defaults are unchanged.

## Manifest

Nothing to do: #185 reduced `world.json` to the world configuration, so
`world::manifest` no longer reads `items` or `crafting`. The `world →
crafting` edge stays in the forbidden list of `tests/module_cycles.rs`.

## Pickup notifications

`UiPlugin` drops the line; no generic replacement. `VoxelPlugin` does not add
it either (a generic plugin may not name `DefaultItem`). Examples that showed
notifications add `PickupNotificationPlugin::<DefaultItem>::new()`.

## Interaction module

`git mv src/world/{mining,placement,mining_overlay}.rs src/interaction/`,
with `src/interaction/mod.rs` re-exporting what `world/mod.rs` re-exported.
`super::{ChunkManager, ChunkModified, record_voxel_edit}` becomes
`crate::world::...`. The prelude, `plugin_category.rs`, `lib.rs` and the doc
links switch paths. No compatibility re-export in `world`: it would keep the
`world → interaction` edge (Engine → Gameplay). The plugin categories do not
change (`MiningPlugin` / `PlacementPlugin` were already Gameplay).

## Cycle test

`tests/module_cycles.rs`, std only. For each entry of `src/` (a `.rs` file or
a directory, `lib.rs` and `prelude.rs`, `plugin_category.rs` and
`test_support.rs` excluded as aggregators/test helpers), it strips line
comments and `#[cfg(test)] mod … { … }` blocks (brace counting, skipping
string and char literals), collects `crate::<name>` paths and
`use crate::{a, b}` groups, builds the graph, computes strongly connected
components (Tarjan) and lists edges inside a component. The test fails on an
edge that is not in `KNOWN_CYCLE_EDGES` and prints it with a hint; it prints,
but does not fail on, baseline edges that are no longer on a cycle, so a pull
request that removes a cycle does not break other pull requests. A second
assertion keeps the edges of this issue out of the baseline.

## Generic types

No new generic parameters. `PausePlugin`, `WorldClockPlugin` are unit
structs.
