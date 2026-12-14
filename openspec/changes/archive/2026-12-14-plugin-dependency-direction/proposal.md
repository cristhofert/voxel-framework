# Plugin dependency direction

Issue #180 (audit of 2026-12-11, finding I2). `CONTRACT.md` section 10 says
dependencies point one way (Convenience → Default Implementation → Gameplay
→ World Data → Engine), with no cycles and no hidden dependency on a plugin
the game did not add, and that generic plugins name no concrete item type.
Today:

- `player` (Gameplay) and the input adapters read `ui::PauseMenuState`
  (Default Implementation), while `ui::pause_menu` reads `player`: a cycle.
- `settings` reads `ui::SaveSettingsRequest`, while the pause menu reads
  `settings`: a cycle.
- `mobs::spawner` (Gameplay) reads the time of day from `DayCycleConfig`, a
  presentation plugin's resource in `world::daycycle`.
- `UiPlugin` (and so `VoxelPlugin`) adds
  `PickupNotificationPlugin::<DefaultItem>`: a game with its own `ItemType`
  silently gets notifications for `DefaultItem` only.
- Mining and placement, Gameplay rules that read `items`, `content` and
  `player`, live in the Engine module `world`.

## Scope

1. New Engine module `pause` with the state `PauseState { Playing, Paused }`
   and `PausePlugin` (registers the state, runs `GameplayInputSystems` only
   while `Playing`, releases mouse buttons on resume). `player`,
   `camera_response`, the crosshair and the input adapters read
   `PauseState`. The pause menu's own screens become the sub-state
   `PauseMenuState { Main, Settings }` of `PauseState::Paused` (owner's
   choice of 2026-12-13). `PauseMenuPlugin` adds `PausePlugin` when the game
   did not.
2. `SaveSettingsRequest` moves to `settings`; `ui` no longer defines it.
3. New Engine resource `WorldClock` (time of day and day length) advanced by
   `WorldClockPlugin`. Mob spawn windows read it. `DayCyclePlugin`,
   `DayCycleConfig` and `SunLight` move to `lighting::daycycle`;
   `DayCyclePlugin` reads the clock (and adds `WorldClockPlugin` when
   missing) and keeps only the light parameters.
4. The manifest's dependency on `crafting` is not handled here: #185 made
   `world.json` hold only the world configuration, so `world::manifest`
   reads neither `items` nor `crafting`.
5. `UiPlugin` no longer adds `PickupNotificationPlugin::<DefaultItem>`; a
   game adds `PickupNotificationPlugin::<I>` for its item type.
6. Mining, placement and the mining overlay move from `world` to a new
   `interaction` module (`interaction::mining`, `interaction::placement`,
   `interaction::mining_overlay`). `world` keeps raycast, reach, voxel
   edits and `GameplayInputSystems`.
7. An integration test computes the graph of top-level modules from the
   sources and fails when a cycle uses an edge that is not in its baseline
   of known cycle edges.

Out of scope: the other cycles the test baselines (for example
`chunk` ↔ `world`, `world` → `generator::asteroid` / `skybox` in
`world::config`); the input bindings (#181); where world data is stored
(#196).

Affected: new `src/pause.rs`, `src/interaction/`, `src/world/clock.rs`;
`src/ui/pause_menu.rs`, `src/ui/crosshair.rs`, `src/ui/mod.rs`,
`src/player/mod.rs`, `src/player/camera_response.rs`, `src/settings.rs`,
`src/mobs/spawner.rs`, `src/lighting/`, `src/world/` (`mod.rs`, `config.rs`,
`manifest.rs`, `daycycle.rs` moved, `mining*.rs` / `placement.rs` moved),
`src/items`, `src/audio`, `src/fragments`, `src/crafting`, `src/content`
(paths), `src/lib.rs`, `src/prelude.rs`, `src/plugin_category.rs`, examples,
README, AGENTS.md, CONTRACT.md, CHANGELOG, new `tests/module_cycles.rs`.

## Consumer impact (breaking, 0.15.0)

- `PauseMenuState::Playing` / `Paused` → `PauseState::Playing` / `Paused`
  (`voxel_framework::pause`); `PauseMenuState::Settings` stays, and the
  menu's first screen is `PauseMenuState::Main`. Gate gameplay on
  `in_state(PauseState::Playing)`.
- `ui::SaveSettingsRequest` → `settings::SaveSettingsRequest`.
- `world::{DayCyclePlugin, DayCycleConfig, SunLight}` →
  `lighting::{...}`; `DayCycleConfig::{time_of_day, day_length_secs}` →
  `WorldClock::{time_of_day, day_length_secs}` (`world::WorldClock`).
- `world::{mining, placement, mining_overlay}` and their re-exports →
  `interaction::...` (the prelude keeps exporting the same names).
- `VoxelPlugin` / `UiPlugin` no longer show pickup notifications; add
  `PickupNotificationPlugin::<I>::new()`.

Rollback: revert the PR. No saved file changes format.
