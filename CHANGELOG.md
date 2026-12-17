# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.16.2] - 2026-12-17

No API change. Saving changes behavior in two cases, listed below: a new
inventory file is no longer private, and a save over a read-only or
hard-linked file, or through a dangling link, now fails instead of
replacing it.

### Changed

- Every saved file goes through one atomic writer (audit item I5). The
  inventory files of `save_inventory` / `save_player_inventory` no longer
  have a writer of their own, and the rules the inventory had now apply to
  chunk files, `player_data.json`, `settings.json`, `world.json` and
  automation reports too: a symlinked save is updated through the link
  (before, the link was replaced by a regular file), and a read-only target,
  a target that is not a regular file, a dangling link or a Unix file with
  several hard links is rejected with a logged error instead of being
  replaced.
- A new inventory file is no longer private (0600 on Unix, owner-only ACL on
  Windows): it gets the platform's default permissions, like every other
  file of the world. An existing file keeps its permissions.

### Removed

- The `items` feature no longer depends on `tempfile` or, on Windows,
  `windows-sys`.

## [0.16.1] - 2026-12-17

No change for games: every public path stays.

### Changed

- The top-level modules have no dependency cycle any more (`CONTRACT.md`
  §10, issue #234). `GeneratorSystems`, `MeshSystems`,
  `PendingChunkMeshes`, `SfxEvent`, `SfxRequest`, `PitchedSfxRequest`,
  `VoxelBroken`, `VoxelPlaced`, `ItemType` and `DefaultItem` are defined
  in internal modules and re-exported at every path they had, so games
  compile unchanged. `ATTRIBUTE_TEXTURE_LAYER` is defined next to the
  chunk material and is also public as
  `render::material::ATTRIBUTE_TEXTURE_LAYER`.

## [0.16.0] - 2026-12-16

Breaking only for games that turn the default features off: a game with
`default-features = false` that uses the built-in UI or `DefaultAudioPlugin`
adds `ui` and/or `audio` to its features. With default features nothing
changes.

### Added

- Cargo features `audio` and `ui`, both on by default (audit item I4).
  `audio` enables Bevy's `bevy_audio` and `vorbis` and `DefaultAudioPlugin`;
  `ui` enables Bevy's UI and text stack, the `ui` module and
  `CraftingUiPlugin`. A dedicated server, a headless tool or a game with its
  own UI and sound can turn them off and no longer compiles `rodio`, `cpal`,
  `alsa-sys` (no ALSA development package needed on Linux), `taffy`,
  `cosmic-text` or the embedded Noto fonts.

### Changed

- `SfxPlugin`, `SfxEvent`, `SfxRequest`, `PitchedSfxRequest`, `SfxConfig`
  and `SfxFilter` stay available without `audio`; `AutomationId`,
  `PausePlugin`, `SettingsPlugin` and the hotbar logic stay available
  without `ui`.
- `VoxelPlugin` adds `UiPlugin` only with `ui`. `HeadlessPlugins` registers
  `Font` storage only with `ui` and `AudioSource` storage only with `audio`.
- `automation` now implies `ui`.
- Examples that draw UI or play sound list `ui` / `audio` in their
  `required-features`.

### Migration

```toml
# Before (0.15), with default features off:
voxel-framework = { version = "0.15", default-features = false, features = ["items"] }
# After (0.16), keeping the built-in UI and sound playback:
voxel-framework = { version = "0.16", default-features = false, features = ["items", "ui", "audio"] }
```

## [0.15.1] - 2026-12-15

Additive: games built on 0.15.0 compile unchanged.

### Added

- `HotbarPlacement`: the distance in logical pixels from the bottom edge of
  the window to the hotbar's slot row (default 16, as before). Read every
  frame, in both HUD modes, so a game can raise the hotbar, for example to
  leave room for a downward visor arc (#229).

### Fixed

- Visor HUD edges: elements turned or scaled by `HudMode::Visor` had
  stair-stepped outer edges, because Bevy blends a UI node's edge only inside
  its own rectangle. Plain backgrounds and square borders of those elements
  are now drawn with a fully blended edge, and while anything is drawn in
  perspective the glyph atlases of smoothed fonts are sampled linearly, so
  text stays smooth also under `ImagePlugin::default_nearest()`. Item icons
  and rounded borders keep Bevy's drawing; the flat mode is unchanged (#229).

### Changed

- The crate enables Bevy's `bevy_ui_render` feature, which the edge
  smoothing extends. Every game that draws the framework's UI already
  enabled it.

## [0.15.0] - 2026-12-14

Breaking: most games need changes. The prelude holds the game-facing API
only; the hotbar has 9 slots plus one equipment slot in `PlayerInventory`;
the player's health is a stat and effects belong to the game; hardness,
tools and drops are game data in the registries; keys and buttons are
`InputAction`s and mining, placement and the crosshair need an
`InteractionCamera`; the mining adapter breaks one voxel by default;
`WorldStorage` chooses where a world is stored; the pause is `PauseState`;
`DefaultVoxel` is the neutral block palette, and the asteroid generator
and its palette are behind the `asteroid` feature; and chunk files
written by 0.15 cannot be read by 0.14 or older (older files still load).
Every entry marked **Breaking** under Changed says what to change.

### Added

- A HUD element's style can follow a value without replacing its
  definition: `HudElementDefinition::style_when(condition, style)` lays a
  `HudStyleOverride` over the element's own style while the new
  `HudStyleCondition` holds: a published `Bool` is true
  (`HudStyleCondition::flag`), or the clamped ratio of a published `Scalar`
  is below or at least a threshold (`ratio_below`, `ratio_at_least`).
  Holding rules apply in the order they were added, a later one winning for
  the fields it sets; the style follows the values in the same render pass
  and keeps the element's entities. A rule whose value is missing or of
  another kind does not apply and is reported with a `HudDiagnostic` whose
  binding is the new `HudBindingKind::Style`; a non-finite threshold is
  rejected with the new `HudDefinitionError::NonFiniteStyleThreshold`.
  `HudElementSnapshot` has a new `conditional_styles` field. Source-breaking
  for code that builds `HudElementSnapshot` with a struct literal or matches
  `HudBindingKind` or `HudDefinitionError` exhaustively (#199).
- Stats report bounds and thresholds. `StatDefinition::threshold(value)`
  adds an author-defined threshold (`thresholds()` reads them, sorted and
  inside the bounds; `StatDefinitionSnapshot::thresholds` carries them), and
  every `StatChanged` lists in its new `crossings` field the bounds the change
  reached and the thresholds it crossed (`StatCrossing { mark: StatMark,
  direction: StatDirection }`), in the order the value passed them.
  `reached_min()`, `reached_max()`, `crossed_down(t)` and `crossed_up(t)`
  answer the usual questions; a stat held at a bound sends nothing, so a game
  reacts once when a stat runs out. `StatDefinition::crossings(previous,
  current)` is the pure function behind it. Source-breaking for code that
  builds `StatChanged` or `StatDefinitionSnapshot` with a struct literal
  (#198).
- Every `StatSet` holds the registered stats: a set inserted on an entity
  receives the stats registered at that moment, and a stat registered later
  reaches the `StatSet` resource and every `StatSet` component before the
  next `Update`, with `VoxelStatsPlugin` or `PlayerPlugin`. Stored values are
  never overwritten. Rebuilding a set with `StatSet::from_registry` after a
  registration is no longer needed; `len`, `iter` and `snapshot` now list
  those stats too (#198).
- `PlayerRespawnSystems`, the system set of `health_system` and
  `respawn_system`. A game system that sends `PlayerDied` or `PlayerDamaged`
  ordered `.before(PlayerRespawnSystems)` has the death and the respawn in the
  same frame, without ordering against the player's internal systems (#198).

- The framework now requests the sound events it defines but never sent:
  `SfxPlugin` writes `SfxEvent::Mining` from `MiningProgress` (when a voxel
  starts being mined, then every `SfxConfig::mining_interval` seconds,
  default `0.25`, never on the break frame) and `SfxEvent::HotbarScroll`
  from `HotbarSelectionChanged` (feature `items`); `DropsPlugin` writes
  `SfxEvent::ItemPickup` at the drop's position next to each
  `ItemPickedUp`. Files registered for these events now play with no game
  system. A game that wrote these requests itself now gets two and removes
  its own system. New public items: the field `SfxConfig::mining_interval`
  (source-breaking for `SfxConfig` struct literals), the systems
  `mining_progress_sfx_system` and `hotbar_sfx_system`, and
  `MiningSfxState` (#202).
- `HeadlessPlugins`, a stand-in for `DefaultPlugins` that runs a game's
  composition of framework plugins with no window, GPU or audio device, for
  integration tests, smoke runs and tools: Bevy's task pools, time, frame
  count, assets, states and keyboard/mouse input (with the `MouseMotion` and
  `MouseWheel` messages), plus `HeadlessAssetsPlugin`, which registers empty
  `Mesh`, `Image`, `StandardMaterial`, `Font` and `AudioSource` storage.
  `HeadlessPlugins::without_generation()` adds `GenerationOffPlugin`, which
  keeps `GeneratorSystems` from running while the generator plugins stay in
  the app. A game no longer needs input and time resources or a task-pool
  run condition in its own app builder for tests. Saved data still goes
  under `worlds/<name>/` (#197).
- One voxel edit path: `VoxelEdits<V>` (a system parameter with `get`, `set`
  and `set_many`) and the pure functions `edit_voxel` / `edit_voxels` write
  voxels of loaded chunks by world-voxel coordinate, mark the chunk dirty,
  update the exposed-face record and send `ChunkModified` for the chunk and
  the loaded neighbours whose border the voxel touches. A batch sends each
  `ChunkModified` once. Mining, the mining adapter's 2×2 patch, placement
  and `set_voxel_at` go through it (#208).
- Automation scripts and the remote `voxel.run` method can drive the mouse:
  `mouse_button` presses, holds or releases a button (`left`, `right`,
  `middle`, `back`, `forward`, with the `tap` / `press` / `release` actions of
  `key`), and `scroll` turns the wheel by `y` lines (one `MouseWheel` message
  for the primary window). The cursor does not move. Systems that read
  `ButtonInput<MouseButton>` or `MouseWheel` messages, such as the mining,
  placement and hotbar input, can now be checked from a script;
  `examples/automation/mouse_input.json` does it in `survival_terrain`. Only with the
  `automation` feature. Source-breaking for code that matches
  `AutomationStep` exhaustively: it has two new variants, and the new
  `MouseButtonName` names the buttons (#188).

- Visor HUD mode: the `HudMode` resource (`Flat` by default, or
  `Visor(VisorHudConfig)`) draws the hotbar with its held-item label and the
  left and right HUD panels in perspective, as if projected on a helmet
  visor. `VisorHudConfig` has `hotbar_tilt_deg` (−30 to 60), `hotbar_curve`
  (−1 to 1 slot sizes), `slot_gap` (slot sizes), `side_tilt_deg` (0 to 45,
  right mirrors left), `perspective` (0.5 to 3 viewport widths) and
  `panel_backdrop_alpha`; its default looks exactly like the flat mode, and a
  game that sets nothing renders as before. It is read every frame, it is
  `serde` data, and pointer hit-testing follows the drawing. `VisorHudZone`
  puts a game's own panel in a zone, and `register_visor_setting` with
  `VisorHudParam` exposes a parameter as a player setting. The automation
  `ui_list` rect of a rotated, scaled or sheared node is now the box around
  it as drawn. `visual_check` has `--hud-panels` and `--visor*` flags (#194).

### Changed

- **Breaking (visible):** every `[f32; 4]` color of the UI configuration is
  sRGB with straight alpha (#200). `HudTheme` and `HudStyleOverride` colors
  were read as linear and are now read as `Color::srgba`, like
  `LoadingScreenConfig`, `PickupNotificationConfig` (and the
  `PickupNotificationLayout` colors), `HotbarUiConfig`, `HotbarSlotStyle`,
  `CrosshairConfig` and `CrosshairStyle`, whose docs said "linear sRGB" in
  places and now say sRGB; those are read as before. A game passes one
  palette, the same arrays as `VoxelType::color`, to all of them. The
  default `HudTheme::foreground_color` is now `[0.4845, 0.9063, 1.0, 1.0]`,
  the sRGB value of the old default, so the default HUD looks the same.
  HUD colors a game chose as linear are drawn lighter: drop the conversion
  to linear, or register
  `Color::linear_rgba(r, g, b, a).to_srgba().to_f32_array()` to keep a color
  as it was. No field changes type.

- **Breaking:** `world.toml` has no `[lighting]` or `[skybox]` section any
  more, and `world.json` is a read contract. `WorldConfig::lighting`,
  `WorldConfig::skybox`, `LightingConfig`, `SkyboxConfigToml` and
  `WorldConfig::build_skybox_config` are removed: nothing applied them.
  `world.json` (schema version 2) now holds exactly `world_name`, `seed`,
  `spawn_position`, `load_distance`, `unload_distance` and `asteroids`, and
  `WorldConfig::from_world_dir` restores all of them; it used to reset the
  asteroid settings to their defaults, so a reopened `basic_world` generated
  different asteroids. The never-read palette, item, drop, recipe, audio,
  player speed and lighting fields are dropped, with `VoxelPaletteEntry`,
  `ItemEntry`, `RecipeEntry` and `DropEntry`. `WorldManifestPlugin` is no
  longer generic, and it, `WorldManifest` and `from_world_dir` no longer
  need the `crafting` feature. New: `WorldManifest::from_config` and
  `WorldManifest::into_config` (#185).

  Migration: a `world.toml` with `[lighting]` or `[skybox]` still loads,
  with those sections ignored; insert `SceneLightingConfig` (with
  `SceneLightingPlugin`) and `SkyboxConfig` instead.
  `WorldManifestPlugin::<V, I>::new("Name")` becomes `WorldManifestPlugin`.
  A version-1 `world.json` still reads (its asteroids take the defaults);
  delete it to have it rewritten with the world's current `world.toml`.
  Tools that read the palette, drops or recipes from `world.json` read the
  registries instead (`snapshot()`, `CraftingRegistry::recipes`).
- **Breaking:** the hotbar has 9 slots and the player inventory is the new
  `PlayerInventory<I>` component: the hotbar slots and one equipment slot,
  with private fields, no built-in storage (#176). It replaces
  `ContainerComponent<I>` + `PrimaryContainer` as the player inventory, and
  `PrimaryContainer` is removed; `ContainerComponent<I>` stays a general
  container of the game's own. `HOTBAR_SLOTS = 9`. `HotbarState` has private
  fields: `selected()` (always a valid slot) and `slot_count()`;
  `HotbarState::new(n)` is removed. Another size comes only from the opt-in
  `HotbarLayoutPlugin::new(n)` (in no bundle), which sets `HotbarLayout` and
  `HotbarState`; spawn the inventory with `PlayerInventory::with_layout`.
  `Inventory<I>` has private fields: `capacity()`, `slots()`, `slot(i)`, and
  the checked writes `set_slot`, `take_slot`, `remove_from_slot`
  (`InventorySlotError`). Pickup, tool stats, placement, crafting, death
  drops and the hotbar content read `PlayerInventory<I>`; `DeathDropsPlugin`
  also drops the equipment slot. New `save_player_inventory` /
  `load_player_inventory` write a new format (`"format": 2`) and read it or
  the old `save_inventory` file; stacks that do not fit in the hotbar come
  back in `LoadedPlayerInventory::overflow`. A framework older than 0.15
  cannot read the new file. Migration: spawn `PlayerInventory::<I>::new()`
  instead of `(ContainerComponent::<I>::new(n), PrimaryContainer)` and query
  `&PlayerInventory<I>`; for a size other than 9 add `HotbarLayoutPlugin`;
  move extra slots to a `ContainerComponent<I>`; replace field accesses with
  the accessors.
- The `minetest` example is renamed `survival_terrain`, so the framework
  names no existing game: `examples/survival_terrain.rs`, its template
  `examples/survival_terrain.toml`, its assets under
  `assets/survival_terrain/` and the automation script
  `examples/automation/survival_terrain_hud_behind_menu.json`. Run it with
  `cargo run --example survival_terrain`. It now saves in
  `worlds/survival_terrain/`: a save in `worlds/minetest/` is no longer
  loaded; rename that folder to keep it (#178).
- **Breaking:** the prelude holds the game-facing API only: plugins, the
  main resources, components, messages, system sets and traits, and the
  functions a game calls itself. 51 implementation helpers, plugin-internal
  systems and low-level algorithms left it; each stays public at its module
  path, so the fix is one `use` line (#183):
  - `voxel_framework::chunk::persistence::{chunk_filename, load_chunk, save_chunk}`
  - `voxel_framework::noise::{fbm, hash3, value_noise}`
  - `voxel_framework::mesh::{ATTRIBUTE_FACE_EXPOSED, ATTRIBUTE_TEXTURE_LAYER,
    ChunkNeighbors, generate_chunk_material_meshes,
    generate_chunk_material_meshes_with_config, generate_chunk_mesh,
    generate_chunk_mesh_with_neighbors}`
  - `voxel_framework::generator::ChunkTask`,
    `voxel_framework::generator::asteroid::DEFAULT_MINERAL_NOISE_FREQUENCY`
  - `voxel_framework::world::{is_chunk_occluded, capsule_overlaps_voxels,
    resolve_capsule_collision, resolve_sphere_collision,
    sphere_overlaps_voxels}`
  - `voxel_framework::interaction::{mining_input_system,
    placement_input_system, mining_overlay_stage, mining_overlay_transform,
    update_mining_overlay}` (the `interaction` module is new in #180)
  - `voxel_framework::render::chunk_aabb`
  - `voxel_framework::particles::{ambient_particle_size, ambient_particle_state}`
  - `voxel_framework::skybox::{generate_sky_layer, generate_sky_layout,
    pick_weighted_index, sky_brightness, sky_diamond_mesh, sky_twinkle_timing}`
  - `voxel_framework::lighting::{light_rotation, placed_light_chunk,
    select_active_lights}`
  - `voxel_framework::items::{load_inventory, save_inventory,
    load_player_inventory, save_player_inventory, LoadedPlayerInventory}`
  - `voxel_framework::ui::crosshair_target_system`
  - `voxel_framework::player::{default_health_stat, health_system,
    player_chunks_loaded, player_rest_while_paused, respawn_system}`,
    `voxel_framework::player::persistence::{load_spawn_position,
    save_spawn_position}`
  - `voxel_framework::settings::{load_settings_system, save_settings_system,
    RENDER_DISTANCE_STEP, RENDER_DISTANCE_UNLOAD_MARGIN}`

  `profile_span!` is hidden from the documentation (`#[doc(hidden)]`); it was
  an internal profiling aid.

- **Breaking:** one resource chooses where a world is stored. The new
  `WorldStorage` holds a root directory and a world name (default `worlds` and
  `world`, relative to the working directory, so existing saves stay where
  they are), or no storage at all (`WorldStorage::disabled()`). Chunks
  (`chunks_dir()`), `player_data.json` and `world.json` (`world_dir()`) and
  `settings.json` (`settings_file()`) follow it. `PersistencePlugin`,
  `PlayerPlugin`, `SettingsPlugin` and `WorldManifestPlugin` read it when they
  use a path and only add the default when the game inserted none, so it can
  be inserted before or after them. With no storage nothing is read or
  written: chunks are generated and never saved, the player spawns at
  `PlayerConfig::spawn_position`, settings keep their values, no manifest is
  written. Removed: `PlayerPlugin::with_world`,
  `PersistencePlugin::with_world`, `SettingsPlugin::with_world` (it is now a
  unit struct), `WorldDataDir`, `PersistenceConfig::save_dir`, `SettingsFile`,
  `PersistedSettings::save` / `load` and `WorldConfig::world_data_dir`;
  `WorldConfig::from_world_dir(name)` becomes `from_storage(&WorldStorage)`.
  `try_load_chunk`, `save_spawn_position` and `load_spawn_position` take
  `impl AsRef<Path>`. Migration: drop the world name from the plugin
  constructors and insert `WorldStorage::new("worlds", name)` once; a test
  uses `WorldStorage::new(temp_dir.path(), "test")` or
  `WorldStorage::disabled()`; read paths from `WorldStorage` instead of
  `WorldDataDir`, `PersistenceConfig::save_dir` or `SettingsFile`; use
  `PersistedSettings::save_to` / `load_from` with
  `WorldStorage::settings_file()` (#196).

- **Breaking:** saved files are replaced atomically, chunk files carry a
  versioned header, and write errors are reported. Chunk files,
  `player_data.json`, `settings.json`, `world.json` and automation reports
  are written to a temporary file in the same directory, synced and renamed
  over the old file, so a crash mid-write no longer leaves a truncated save.
  New chunk files start with `VXCH` and the format version `1`; headerless
  files from older versions still load, but 0.14 and older cannot read the
  new files. `save_spawn_position` and `PersistedSettings::save_to` now return
  `std::io::Result<()>`, and the
  settings plugin logs a failed save instead of discarding it. Every message
  the framework printed with `eprintln!` is now an `info!`, `warn!` or
  `error!` event of the `tracing` crate (the macros `bevy::log` re-exports),
  so it follows the game's `LogPlugin` filter; a game without a log
  subscriber no longer sees them. `tracing` becomes a regular dependency
  (it already was one of Bevy's) and the `tracing` feature only turns on the
  profiling spans (#182).
- **Breaking:** plugin dependencies point one way (#180).
  - The pause is the new Engine state `pause::PauseState { Playing, Paused }`,
    registered by the new `PausePlugin`, which also runs
    `GameplayInputSystems` only while `Playing` and releases the mouse
    buttons on resume. The player, the camera response, the crosshair and
    the input adapters read it, so a game with its own pause screen sets it
    directly. `PauseMenuPlugin` adds `PausePlugin` and keeps its screens in
    the sub-state `PauseMenuState { Main, Settings }`, which exists only
    while paused. Migration: `PauseMenuState::Playing` / `Paused` →
    `PauseState::Playing` / `Paused`; the menu's first screen is
    `PauseMenuState::Main`.
  - `SaveSettingsRequest` moves from `ui` to `settings`.
  - The time of day is the new Engine resource `world::WorldClock`
    (`time_of_day`, `day_length_secs`), advanced by `WorldClockPlugin` in
    `WorldClockSystems`. Mob spawn windows read it and no longer need a
    lighting plugin. `DayCyclePlugin`, `DayCycleConfig` and `SunLight` move
    from `world` to `lighting`; `DayCyclePlugin` adds `WorldClockPlugin` and
    follows the clock. Migration: `DayCycleConfig::{time_of_day,
    day_length_secs}` → `WorldClock::{time_of_day, day_length_secs}`.
  - Mining, placement and the mining overlay move from `world` to the new
    `interaction` module (`interaction::{mining, placement,
    mining_overlay}`); `world` no longer re-exports them. The prelude exports
    the same names.
  - `UiPlugin`, and so `VoxelPlugin`, no longer adds
    `PickupNotificationPlugin::<DefaultItem>`: add
    `PickupNotificationPlugin::<I>::new()` for your item type.
  - New `tests/module_cycles.rs` fails on a new dependency cycle between
    top-level modules.
- **Breaking:** input bindings and an explicit interaction camera (#181).
  Every built-in system that reads a key or a mouse button (player movement,
  look and cursor, hotbar, mining and placement adapters, pause menu,
  crafting menu toggle, debug overlay) reads an `InputAction` through the new
  `InputBindings` resource, whose defaults are the previous keys; a game
  rebinds with `set` / `add` / `clear`, turns the wheel's hotbar selection
  off with `scroll_wheel_selects_hotbar`, and reads actions in its own
  systems with the `ActionInput` system parameter. Mining, placement and the
  crosshair target raycast from the one entity with the new
  `InteractionCamera` component instead of the only `Camera3d`, so a second
  3D camera no longer disables them; `spawn_player` puts it on the player
  camera. A game that spawns its own camera and uses `MiningInputPlugin`,
  `PlacementInputPlugin` or `CrosshairTargetPlugin` (or their systems) must
  add `InteractionCamera` to it; without it they do nothing and log one
  warning. New `InteractionRay` system parameter. The automation camera
  steps move the interaction camera when there is one.
- **Breaking:** `record_voxel_edit` is no longer public and left the
  prelude; edit through `VoxelEdits` / `edit_voxel` instead of
  `Chunk::set` + `record_voxel_edit` + `ChunkModified`. `Chunk::states` is
  private: use `get_state` / `set_state`. `Chunk::set` is documented as
  bypassing the edit path on a loaded chunk. `set_voxel_at` no longer sends
  `ChunkModified` when the voxel already held the value and now also sends
  it for the touching border neighbours; mining and placement no longer send
  it for neighbours that are not loaded (#208).
- **Breaking:** neutral defaults; the asteroid generator is optional (#177).
  - `DefaultVoxel` is now the neutral block palette that was
    `DefaultTerrainVoxel` (Air 0, Grass 1, Dirt 2, Stone 3, Sand 4, Wood 5,
    Leaves 6, Gravel 7, Snow 8, Water 9, CoalOre 10, IronOre 11,
    Cobblestone 12, Sandstone 13, Planks 14, Brick 15), and so the default
    `V` of `VoxelCorePlugin`, `VoxelPlugin` and `VoxelContentPlugin`.
    `DefaultTerrainVoxel` remains as a deprecated alias. The former
    five-material `DefaultVoxel` is `AsteroidVoxel` in `generator::asteroid`,
    with the same bytes and its `block_definitions()`.
  - New Cargo feature `asteroid`, off by default, for `generator::asteroid`:
    `AsteroidGenerator` (default palette `AsteroidVoxel`, same output for the
    same configuration), its material types, `AsteroidVoxel` and
    `AsteroidConfigToml`. The prelude no longer re-exports asteroid types.
    The `basic_world` and `visual_check` examples require the feature:
    `cargo run --example basic_world --features asteroid`.
  - `WorldConfig` loses `asteroids`, `build_asteroid_generator()` and
    `asteroid_config()`; the asteroid generator reads its own `[asteroids]`
    section with `AsteroidConfigToml::from_file` / `from_toml_str`, then
    `build_generator()` or `to_config()`. A `world.toml` that still has
    `[asteroids]` parses; `WorldConfig` ignores the section. `world.json`
    no longer holds `asteroids` either; a file that has it still reads,
    with the field ignored.
  - `PlayerMode::default()` (and so `PlayerConfig::default()`) is
    `Grounded { gravity: 20.0, jump_speed: 8.0 }`; free flight is opt-in.
  - `SkyboxMode::default()` is `Color(DEFAULT_SKY_COLOR)`, a light daytime
    blue (new constant in `skybox`), instead of the starfield.
  - `DefaultItem` loses `RockFragment`, `Crystal`, `RareMineral` and the
    deprecated `IronOreItem`; bytes 20–22 now load as `Empty`.
  - Neutral doc examples for stats, effects and the player.

  Migration:
  - Kept the asteroid palette (`VoxelPlugin` without a type parameter, or
    `DefaultVoxel::Rock` / `SiliconCrystal` / `RareMineral`): enable
    `asteroid` and name `AsteroidVoxel` wherever the old `DefaultVoxel` was,
    or define an own `VoxelType`. `DefaultTerrainVoxel` → `DefaultVoxel`.
  - **Saved worlds:** chunks store voxel bytes. A world saved with the old
    `DefaultVoxel` loads correctly only with `AsteroidVoxel`; with the new
    `DefaultVoxel` bytes 1–4 read as Grass, Dirt, Stone and Sand. Saved item
    slots of the removed `DefaultItem` variants load empty.
  - 6DOF default: `PlayerConfig { mode: PlayerMode::FreeFlightSixDof {
    roll_mode: RollMode::Continuous }, ..default() }`.
  - `[asteroids]` / `build_asteroid_generator()`: feature `asteroid`, then
    `AsteroidConfigToml::from_file("world.toml")?.build_generator()`;
    `world_config.asteroid_config()` → `AsteroidConfigToml::...to_config()`.
  - Starfield default: insert `SkyboxConfig { mode:
    SkyboxMode::Starfield(StarfieldConfig::default()) }`.
  - Removed `DefaultItem` variants: an own `ItemType`.

- **Breaking:** the mining input adapter breaks one voxel per completed
  action instead of a 2×2 patch. Area mining is the new opt-in
  `AreaMiningPlugin` (Gameplay, in no bundle), which inserts
  `AreaMiningConfig { size }`: the adapter then also breaks the other voxels
  of a `size × size` square on the struck face (odd sizes centered, even
  sizes toward the hit quadrant). Each extra voxel is checked against the
  tool level and sends `VoxelBroken` and `ChunkModified`; voxels with
  hardness `0.0` are no longer broken by the area. The area also follows a
  voxel that breaks on its first frame. The adapter's reach is the new
  `MiningConfig::reach` (default `6.0`); struct literals of `MiningConfig`
  need the field or `..Default::default()`. Migration: add
  `AreaMiningPlugin::new(2)` to keep the old patch (#173).
- **Breaking:** the player's health is a stat and effects belong to the
  game. `PlayerHealth` is removed: the health is the stat
  `PlayerConfig::health_stat` (default `"health"`) in the `StatSet` that every
  `Player` entity now carries (a required component), with its maximum as the
  stat's upper bound; `PlayerPlugin` registers `default_health_stat` (0 to
  20) when the game has no stat of that id. The spawn point is the new
  `PlayerSpawnPoint` resource and `fall_safe_speed` moves to `PlayerConfig`.
  `health_system` drains the stat and sends `StatChanged`. `StatusEffect`,
  `ActiveEffect`, `ActiveEffects`, `EffectModifiers`,
  `AppliedEffectModifiers`, `StatusEffectsPlugin` and the `player::effects`
  module are removed, with their built-in regeneration and poison; the game
  writes the new `PlayerModifiers` resource (`speed`, `jump`, `gravity`,
  `mining_speed`, `damage_taken`), which movement, the mining adapter and
  damage read. The gravity multiplier is now applied (the old
  `gravity_mult` was not). Mobs hurt the player with `PlayerDamaged`.
  Migration: read the health from the player's `StatSet`, heal with
  `fill_stat`, hurt with `PlayerDamaged`; write `PlayerSpawnPoint` for the
  respawn point; move effect enums to `EffectRegistry` / `ActiveEffectSet`
  and write `PlayerModifiers` from them (#179, step 5).
- **Breaking:** the placement input adapter places the held item.
  `PlacementInputPlugin<V>` is now `PlacementInputPlugin<V, I>` (and
  `placement_input_system::<V, I>`): a right-button press places the voxel of
  the item in the selected hotbar slot of the `PrimaryContainer` and removes
  one item from that slot when the voxel is placed, instead of placing
  `V::from_byte(slot + 1)` without limit. Which voxel an item places is the
  new `ItemDefinition::places(voxel)`, read with
  `ItemRegistry::voxel_for::<V>(item)`; the item snapshot gains
  `places_voxel_byte`. The new constant `INTERACTION_REACH` (6 world units)
  names the reach the mining and placement adapters share; it stays fixed,
  as `CONTRACT.md` section 5 says. `DefaultItem::item_definitions()`
  makes the block items place the `DefaultTerrainVoxel` of the same kind.
  Migration: register `places` for each placeable item and give the player
  those items; call `try_place_voxel` from a game system for infinite placement (#174,
  #179 step 4).
- **Breaking:** drops come from the block drop registry. `DropsPlugin<I>` is
  now `DropsPlugin<V, I>`: when a voxel breaks it looks the voxel up in
  `BlockRegistry<V>` and rolls the drops of its block with the new
  `BlockDropRegistry::drops_for_voxel` (same deterministic chance and count
  rolls, seeded by the voxel position). A voxel without a block definition,
  or a block without drops, drops nothing: the fallback to the item with the
  same byte is gone. `DropTable`, `DropTableEntry`,
  `BlockDropRegistry::to_drop_table` / `apply_to_drop_table` and
  `BlockDropDefinition::to_drop_table_entry` are removed;
  `BlockDropRegistry::replace_drops` overrides the drops of one block. The
  terrain palette ships its former drops as
  `DefaultItem::terrain_block_drops()`, which no plugin registers. The world
  manifest's `drop_overrides` come from the registries, sorted by voxel
  byte. Migration: register each block and turn each
  `DropTable::register(byte, item, min, max)` into
  `register_drop(block_id, BlockDropDefinition::new(item, DropCount::range(min, max)))`;
  add an explicit drop for every block that relied on the byte identity
  (#179, step 3).
- **Breaking:** hardness, mining level and tool data are game data in the
  registries instead of trait methods. `BlockDefinition` gains
  `hardness(..)` / `mining_level(..)` and `ItemDefinition` gains
  `tool(level, speed)`; `BlockRegistry::hardness_of` / `mining_level_of` and
  `ItemRegistry::tool_of` answer for any value (no definition: hardness
  `1.0`, level `0`, a bare hand). `VoxelType::hardness`,
  `VoxelType::mining_level`, `ItemType::tool_level` and `ItemType::tool_speed`
  are removed. `tick_mining` takes the block registry after `chunks`; the
  mining and crosshair adapters and `hotbar_to_tool_system` read the
  registries and treat a missing one as empty. The built-in palettes ship
  their numbers as `DefaultVoxel::block_definitions()`,
  `DefaultTerrainVoxel::block_definitions()` and
  `DefaultItem::item_definitions()`, which no plugin registers by itself.
  `world.json` keeps its fields, filled from the registries, and is now
  written in `PostStartup`. Migration: move each override into the block or
  item definition, register the built-in definitions if the game used the
  built-in palettes, add `VoxelContentPlugin` / `ItemContentPlugin`, and pass
  the registry to `tick_mining` (#179, step 2).
- **Breaking:** `BlockDefinition::engine()` always returns the engine
  properties of its voxel value (`BlockEngineProperties::from_voxel`), which
  is what meshing, collision and rendering read. The setter
  `BlockDefinition::engine_properties` and the constructors
  `BlockEngineProperties::new` and `::empty` are removed; snapshots keep the
  `engine` field. Migration: remove the `engine_properties(..)` call and
  change the block's `VoxelType` implementation (`is_solid`, `color`,
  `alpha`, `texture_layer`) instead (#179, step 1).
- Tests and examples build Bevy without its default features: the
  dev-dependency now lists only what they use (window and platform, UI
  rendering, the default font, PNG textures, tonemapping LUTs, audio). Cargo
  no longer unifies glTF, animation, gizmos, picking, post-processing, scenes,
  gamepad support and `sysinfo` into every test build: the dependency graph of
  the tests goes from 347 to 321 packages. No library or consumer change
  (#186).
- CI runs `cargo fmt --check` and clippy with `-D warnings` (a new Lint job,
  pinned to Rust 1.99.1), and checks every example with exactly the features
  it declares (`scripts/check-examples.sh`); `scripts/ci-local.sh` runs the
  same. `type_complexity` and `too_many_arguments` are allowed for the whole
  crate in `Cargo.toml`; the other warnings were fixed without behavior
  changes (#184).
- **Breaking:** the gameplay input adapters follow input ownership, like
  player movement. `PlayerPlugin` runs `GameplayInputSystems` only while
  `player_input_active` is true (the primary window is focused and its cursor
  captured, or there is no primary window): with a free cursor or an
  unfocused window, `MiningInputPlugin`, `PlacementInputPlugin` and
  `HotbarPlugin` do nothing, and the wheel and number keys no longer change
  the hotbar. `MiningInputPlugin` discards half-done mining (as `stop_mining`
  does) in every frame where the set does not run, whatever condition stopped
  it (pause menu, window, or a condition of the game): the crack no longer
  stays on screen and the next press starts from zero. A game that wired the
  adapter systems by hand with these conditions and its own stop-mining
  system can use `MiningInputPlugin` instead. Automation scripts that mine,
  place or scroll the hotbar in an app with `PlayerPlugin` now need a focused
  window with a captured cursor, as movement already did (#195).

### Documentation

- `CONTRACT.md` states what every game built on the framework has in common
  (world model, player, hotbar, interaction, input, game data, persistence,
  presentation, plugin rules), what a game may change, what the framework
  never does, and what counts as breaking. Each rule is marked as holding
  today or pending with its issue; it records the owner's decision that
  traits are the engine contract and registries hold game data (#179).
- `docs/verification/render-distance-saved.md` records two window checks the
  0.14.0 archive reports listed as never made: a start with a saved render
  distance of 9 chunks, and `survival_terrain` with its load distance of 150 world
  units. `examples/automation/render_distance_saved.json` repeats them. No
  library change.

### Fixed

- The `survival_terrain` example now starts with its tools, dirt and rocks: it
  filled its starting inventory before the container existed, so the
  inventory stayed empty.
- `survival_terrain` and `basic_world` no longer panic at startup in
  `assemble_texture_array` in some runs ("Pixel data, size and format have to
  match"): the grey placeholder of their texture array was a
  `RenderAssetUsages::RENDER_WORLD` image, whose pixels Bevy takes at the
  first extraction, before the examples read them. It now keeps them in the
  main world too (#192).
- The pause menu stops the built-in input adapters: with `PauseMenuPlugin`
  open, a click on a menu button no longer mines or places the voxel behind
  the menu, and the wheel and the number keys no longer change the hotbar
  selection. `MiningInputPlugin`, `PlacementInputPlugin` and `HotbarPlugin`
  now run their systems in the new public `GameplayInputSystems` set, which
  `PauseMenuPlugin` runs only while `PauseMenuState` is `Playing`; when the
  state returns to `Playing`, every mouse button is released, so the press on
  Resume does not keep mining. A game can put its own input systems in the
  set, or configure it with a condition of its own when it has its own pause
  screen. A game that wants mining or placement behind the open menu needs
  systems of its own for that (#175).
- `basic_world` declares the `crafting` feature it needs: with its declared
  `items` alone (`--no-default-features --features items`) it did not compile,
  because `WorldManifestPlugin` and `WorldConfig::from_world_dir` require
  `crafting`. Example only: no library change (#184).
- The `survival_terrain` example hides its own HUD while the pause menu or the
  settings screen is open: the label of the voxel in view and the panel of
  active effects stayed drawn over both. The panel also sat on top of the
  label; it is now below it. `examples/automation/survival_terrain_hud_behind_menu.json`
  shows the four states. Example only: no library change (#168).
- The `survival_terrain` and `basic_world` examples keep a load distance that is not a
  whole number of chunks. Each had its own code to save and apply the
  settings, which set the load distance to the saved count times 16 and the
  unload distance to that plus 32: with the 150 and 200 world units of
  `survival_terrain`, the second start ran with 144 and 176. Both now use
  `SettingsPlugin`, and `--game-settings` of `basic_world` only adds its two
  options. Examples only: no library change (#167).
- The `survival_terrain` and `basic_world` examples no longer show text in Spanish:
  the label of the voxel in view (`Looking at: …`), the title of the
  inventory panel and the message printed when a world's TOML file cannot be
  loaded. The label showed a box instead of its dash when nothing was in
  view; it now reads `Looking at: nothing`. Examples only: no library change.

## [0.14.0] - 2026-12-09

Breaking: `WorldConfig::example` is removed (see Removed). It is the only
change to the public API; code that never named that field compiles
unchanged, and existing `world.toml` files keep loading.

### Added

- `hotbar_terrain` example (#149, feature `items`): hotbar icons registered
  with `ItemIconPalette::register_voxel` in front of a wall of the same
  voxels. `--unlit` and `--no-tonemapping` remove what the scene adds to the
  terrain color. With both, every icon has the same pixel value as its
  terrain; with the defaults the terrain is lit and tonemapped while the UI
  is not, so it looks brighter or greyer than its icon. Measurements in
  `docs/verification/hotbar-terrain.md`. No framework code changes.
- `basic_world` accepts `--game-settings`, which registers a toggle
  (`Sun shadows`) and a stepper (`Flight speed`) with `register_setting`,
  applies them on `SettingChanged`, and keeps the settings with
  `SettingsPlugin`. `examples/automation/game_settings_change.json` presses
  both by id and leaves the settings screen;
  `examples/automation/game_settings_check.json` reads the saved values at
  the next start. The run is recorded in
  `docs/verification/game-settings.md` (#150). No library change.
- `examples/visual_check.rs`: an asteroid field with the player where each
  flag turns on one optional presentation feature of the 0.13 line
  (`--particles`, `--asteroid-classes`, `--camera-response`, `--crosshair`,
  `--mining-overlay`, `--hotbar-style`, `--lighting`, `--static-sky`,
  `--font-display <file>`, `--font-text <file>`), with automation scripts
  `examples/automation/visual_check_*.json`. Requires `items`. No library
  change.

### Documentation

- `docs/verification/0.13.0-and-0.13.1.md` records the verification of the
  thirteen changes of 0.13.0 and 0.13.1 that were archived without a verify
  report: which spec scenarios a test covers, what was looked at in a window
  with `visual_check` and what could not be checked (#151).
- `README.md`, `AGENTS.md`, `llms.txt`, `docs/drops.md` and `docs/hotbar.md`
  were read next to the code (#148). Fixed: two README sections interleaved
  by old diffs (Sound Effects / Lighting, Static Sky / Ambient Particles),
  examples that added a plugin the bundle already includes, a
  `PlayerMovementConfig` example that did not compile, the `world.toml`
  format, the player controls and settings menu tables, and the statement
  that chunks do not stream without `ViewerPosition` (they load around the
  origin and never follow the camera).

### Removed

- `WorldConfig::example` (#158, breaking). The field was documented as the
  example game to run from an `examples/voxel.rs` that no longer exists, and
  nothing read it. Code that reads `config.example` or names `example` in a
  `WorldConfig { … }` literal must drop it. A `world.toml` that still sets
  `example = …` keeps loading: the key is ignored like any unknown key. The
  example TOML files no longer set it, and their header comment now names
  the command that loads them.

### Fixed

- A saved render distance no longer replaces a load distance that is not a
  whole number of chunks (#163). With `SettingsPlugin` and the default 150
  world units, leaving the settings screen saved `9` chunks, and the next
  start set the load distance to 144 and the unload distance to 176 (from
  150 and 200) although the player had changed nothing.
  `PersistedSettings::apply` now compares the saved count with the
  configured distance in whole chunks, as `capture` saves it, and keeps both
  distances when they match.
- The settings screen shows the render distance in effect (#161). With a
  load distance that is an odd number of chunks, such as the default 150
  world units (9 chunks), the screen rounded it up to an even count (10)
  while `PersistedSettings::capture` saved 9, and the first arrow press
  skipped the shown value (10 → 12). The screen now shows 9, the same value
  the file stores, and the arrows move to the next even count (9 → 10 or 8),
  then by two as before. Nothing changes for an even count.

## [0.13.11] - 2026-12-08

### Added

- Weekly dependency audit (#127): a new "Dependency audit" workflow resolves
  a fresh lockfile and runs `cargo audit --deny yanked` against the RustSec
  database every Monday, on changes to `Cargo.toml` and by hand. It fails on
  a vulnerable or yanked crate anywhere in the dependency tree; Dependabot
  alerts, now enabled for the repository, see only the direct dependencies
  because `Cargo.lock` is not tracked. Repository tooling only: nothing
  changes for a game.
- CI guard for determinism (#123): `scripts/check-determinism.sh`, run by a
  new "Determinism guard" job of the Rust CI workflow and by
  `scripts/ci-local.sh`, fails when OS randomness (`thread_rng`,
  `rand::random`, `rand::rng`, `fastrand`, `OsRng`) appears in `src/`, or the
  system clock (`SystemTime::now`, `Instant::now`) in generation, chunk, noise
  or persistence code. Repository tooling only: nothing changes for a game.
- The built-in UI carries stable `AutomationId`s, so automation scripts no
  longer depend on visible text (#128). The arrows of the settings rows,
  which all show the same glyphs, can now be named in a script file.
  - Pause menu: `pause.menu`, `pause.resume`, `pause.settings`, `pause.quit`.
  - Settings: `settings.menu`, `settings.back`, and per row
    `settings.<row>.decrease`, `.increase` and `.value`, where `<row>` is
    `fov`, `sfx_volume`, `render_distance`, `sensitivity`, or
    `custom.<key>` for an option the game registered.
  - Hotbar: `hotbar`, `hotbar.slot.<n>`; with the item content also
    `hotbar.selected_name`, `hotbar.slot.<n>.symbol` and
    `hotbar.slot.<n>.count`.
  - Loading screen: `loading.screen`, `loading.heading`, `loading.status`,
    `loading.bar`, `loading.bar.fill`.
  - The full table is in `docs/automation.md`. No code changes for a game
    and nothing changes on screen; `ui_list` now reports these elements with
    their id, and a game query on `AutomationId` sees them too.
- `examples/ui_styling.rs`: the loading screen with a `LoadingScreenLayout`
  and a retained HUD text element without a panel over bright snow, with
  `--text-shadow` to insert `UiTextShadow::default()` and
  `--generation-delay-ms <ms>` to keep the loading screen up. Feature-free;
  `examples/automation/ui_styling.json` captures both (#119). No library
  change.
- `basic_world` accepts `--outlines`, which outlines the pause-menu and
  settings buttons in one color per interaction state.
  `examples/automation/button_outlines.py` uses it to capture and check
  every button state through the remote endpoint (#118). `docs/automation.md`
  explains how to hover and press a button with Bevy's remote methods.

### Fixed

- A fast landing no longer pushes the player sideways or into the ground
  (#141). `player_resolve_collision` moved the capsule first and pushed it
  out of the terrain afterwards: at the speed of a long fall and a low frame
  rate the capsule ended more than a voxel deep, and the push-out went
  sideways, in the worst case from voxel to voxel across chunks. The
  collision is now resolved in steps of half the capsule radius along the
  movement of the frame, and voxel faces are resolved before edges and
  corners. Visible change: the player lands on the surface under the place it
  fell from, and stops at a wall it flies into, at any speed and frame rate.
  A slow movement (less than 0.3 units in a frame) is resolved once, as
  before. No code changes for a game.

- Built-in UI text with a font whose weight is not 400 is drawn in that font
  (#115). With `UiFonts::new(DejaVu Serif Bold, DejaVu Sans Mono)` the titles
  were drawn in the mono face.
  - Cause: Bevy 0.18 asks the text engine for the family of the file at the
    weight of `TextFont::weight`, 400 by default, and the engine takes a face
    of that family only at exactly that weight. A bold or light file was
    skipped and a fallback face drew the text; on Linux that is the first
    loaded font of a list that includes `Noto Sans`, `DejaVu Sans` and
    `DejaVu Sans Mono`.
  - The loading screen, retained HUD, hotbar, pickup notifications, pause
    menu and settings screen now set `TextFont::weight` of their text to the
    weight class of its font file once the font is loaded, and again when
    the font changes or is reloaded.
  - Text of the game is not changed. The README ("UI Fonts") shows how to set
    the weight for it. No code changes for a game.

- Settings screen: a label wider than its column no longer wraps onto a
  second line (#125). The label column was 200 px wide whatever the font, so
  a registered setting with a long name, or a wide text face, broke in two
  and made its row taller than the others.
  - A label now stays on one line and the label column is as wide as the
    widest label (never narrower than the 200 px it had), like the value
    column since 0.13.10.
  - With the default font and the built-in rows nothing moves. A longer
    label widens the panel when `PauseMenuTheme::panel_width` is `Auto`;
    with a fixed `panel_width` it overflows the panel instead of wrapping.
    No code changes for a game.

- The crosshair is no longer drawn over the pause menu and the settings
  screen (#126). With the default theme the menu has no opaque panel, so the
  crosshair showed among the settings rows.
  - `CrosshairPlugin` hides the crosshair while `PauseMenuState` is `Paused`
    or `Settings`, and shows it again on `Playing`, in the same frame.
  - It writes the crosshair's visibility only when the menu state changes,
    and never in a game without `PauseMenuPlugin`. No code changes for a
    game.

## [0.13.10] - 2026-12-07

### Fixed

- Settings screen: a value wider than its column no longer wraps onto a
  second line (#105). The column was 80 px wide whatever the font, so the
  built-in `10 chunks` of Render Distance broke in two and made its row
  taller than the others.
  - The value column is now as wide as the widest value any row can show
    (never narrower than the 80 px it had), and a value stays on one line.
    The rows share that column, so their buttons stay aligned.
  - The column does not change width while the player changes a value: each
    row reserves room for its widest value. For a registered setting that is
    `On`/`Off` for a toggle and the smallest and largest number for a
    stepper.
  - Visible change: with the default font the value column is 105 px wide
    instead of 80, so the increase buttons sit 25 px further right. No code
    changes for a game.

## [0.13.9] - 2026-12-07

### Changed

- The pause menu and the settings screen follow `UiFonts`, so a game names
  its two typefaces once (#102). The titles (`PAUSED`, `SETTINGS`) use
  `UiFonts::display`; buttons, labels and values use `UiFonts::text`.
  - Visible change: a game that set `UiFonts::display` now sees it on the two
    menu titles, which used `PauseMenuConfig::font` before.
  - Visible change: a game that set `UiFonts::text` and left
    `PauseMenuConfig::font` alone now gets `UiFonts::text` in the menus
    instead of the embedded NotoSans.
  - Nothing changes for a game without `UiFonts`, or with a field left at its
    default handle. A `PauseMenuConfig::font` the game set itself stays the
    font of the menu text.
  - The menus read `UiFonts` when they open. `PauseMenuConfig::symbol_font`
    is not affected.

### Fixed

- README: the `PauseMenuConfig` example under "Customizing the font" left out
  `symbol_font` and did not compile.

## [0.13.8] - 2026-12-06

### Added

- `DropLifetime`: one duration for every item lying in the world (#101).
  While the game has inserted `DropLifetime::new(secs)`, the drops of a
  broken voxel, of `spawn_dropped_item` and of a death with
  `DeathDropsPlugin` all last `secs`; `DropLifetime::forever()` never
  expires them. No plugin inserts the resource, and without it nothing
  changes: a drop lasts `DROP_LIFETIME_SECS` (60 seconds) and the drops of a
  death last `DeathDropsConfig::lifetime`, which is not used while a
  `DropLifetime` exists. The value is read when a drop appears, so a change
  applies to later drops.

## [0.13.7] - 2026-12-06

### Added

- Interface styling a game could not express (#98). Nothing changes on
  screen until a game inserts or edits one of these resources.
  - `UiTextShadow { offset, color }`: a shadow behind the text of the
    retained HUD, the hotbar and the pickup notifications. No plugin inserts
    it. The `ShadowedText` marker component gives text of the game the same
    shadow.
  - `PauseMenuButtonOutlines { button, secondary_button }` with
    `ButtonOutline { width, normal, hovered, pressed }` and
    `ButtonOutline::solid`: a border on the pause-menu and settings buttons,
    inside their current size. With a transparent `ButtonColors` a button is
    only an outline.
  - `LoadingScreenLayout`: an optional `heading` that stays above the
    progress line, `status_format` with `{loaded}`, `{total}` and `{percent}`,
    font sizes, and `bar_width`, `bar_height`, `bar_margin_top`.
    `LoadingScreenLayout::status_text` returns the line for a progress value.

## [0.13.6] - 2026-12-06

### Added

- Player death resolved by the framework (#95).
  - `PlayerRespawned { died_at, respawn_at }` message, sent by
    `respawn_system` once per respawn, after the player was moved. Several
    `PlayerDied` messages in one frame give one respawn.
  - A game can send `PlayerDied` itself for a cause of death of its own; the
    respawn is the same as for a death by damage.
  - `spawn_dropped_item(commands, item, count, position)`,
    `DroppedItem::new(item, count)`, `DROP_SPAWN_VELOCITY` and
    `DROP_LIFETIME_SECS`: a game puts items into the world as ordinary drops.
    The drops of a broken voxel are made the same way, with the same values
    as before.
  - `DeathDropsPlugin<I>` (feature `items`, added by the game, in no bundle):
    on each respawn, every stack of the `PrimaryContainer` becomes a drop at
    the place of death. `DeathDropsConfig { lifetime, velocity }` defaults to
    an ordinary drop.

### Fixed

- A death through `PlayerDamaged`, or through `PlayerHealth::health` set to
  zero, left the player where it died: only a lethal fall moved it, so a
  player in free flight never respawned. Every death now moves the player to
  `PlayerHealth::spawn_position`, at rest, in the frame of the death. A game
  that moved the player itself as a workaround keeps working.
- On a death the viewer went to `PlayerConfig::spawn_position` and not to
  `PlayerHealth::spawn_position`, the respawn point a game can move at
  runtime.
- Fall damage was taken twice: once by `player_fall_damage` and again by
  `health_system` when it read the `PlayerDamaged` message of the fall. It is
  now taken once, by `health_system`, so a fall hurts half as much as it did
  and damage resistance applies to it.

### Changed

- `player_fall_damage` no longer changes `PlayerHealth` or moves the player,
  and `respawn_system` does the whole respawn. `PlayerPlugin` adds both with
  `health_system` in the right order. An app that adds these systems by hand
  needs all three: `player_fall_damage`, then `health_system`, then
  `respawn_system`.

## [0.13.5] - 2026-12-05

### Added

- Options defined by the game in the settings menu (#87).
  - `App::register_setting(SettingDef)` through `RegisterSettingExt`, with
    `SettingDef::toggle(key, label, default)` and
    `SettingDef::stepper(key, label, min, max, step, default)`.
  - The settings screen of `PauseMenuPlugin` lists them after the built-in
    options, in registration order, with the same theme and controls.
  - `CustomSettings` resource (`bool`, `number`, `value`, `set`, `step`,
    `display`, `defs`) and the `SettingChanged { key }` message, written when
    the player presses a control and at startup for each loaded value that
    differs from the current one. The framework does not interpret the
    options; the game reacts to the message.
  - `SettingsPlugin` saves the values in the same `settings.json`, under
    `custom`, and loads them at startup. A value that is missing, of the
    wrong kind or out of range falls back to the default or the nearest
    limit. Without registered options the file is unchanged.
  - `PersistedSettings` has no new field; `PersistedSettings::save` by hand
    writes only the four built-in values.

### Fixed

- Hotbar icons read their color as sRGB (#85). `VoxelType::color` was
  documented as linear, the mesher and the drop visuals read it as sRGB, and
  `ItemIconPalette` read it as linear, so the icon of a material was much
  lighter than its terrain (0.28 per channel was shown as about 0.57).
  - `VoxelType::color`, `ItemType::color`, `VoxelPalette::color_of` and
    `ItemIconPalette::register` are now documented as sRGB, which is how the
    terrain and the drops already read them. Terrain and drops do not change.
  - **Visible change:** icons registered with `ItemIconPalette::register` or
    `register_voxel` are drawn darker and more saturated than before, equal
    to the terrain. A game that compensated by registering lightened colors
    should register the plain color.

## [0.13.4] - 2026-12-05

### Added

- Stack limit per item (#84). `ItemType::max_stack(&self) -> u32`, defaulted
  to `u32::MAX`, so existing item types keep every unit in one slot.
  - `Inventory::add` (and `ContainerComponent`) tops up the stacks of the
    item up to the limit, opens new slots for the rest and returns what does
    not fit. With a limit an inventory can become full.
  - Pickup leaves the part of a drop that does not fit in the world, and an
    atomic crafting exchange whose output needs more slots than there are
    fails with `CapacityExceeded` and changes nothing; both already worked
    this way for a full inventory.
  - The limit applies when items are added. A stack already above it (from
    a file saved with a higher limit) is kept and receives nothing more. A
    limit below `1` counts as `1`.

## [0.13.3] - 2026-12-04

### Fixed

- The player no longer coasts after a pause (#81). `PlayerPlugin` zeroes
  `Player::velocity` and `Player::vertical_velocity` while the pause menu is
  open, through the new public system `player_rest_while_paused`. Before, the
  movement systems stopped running and the player resumed with the velocity
  it had when the menu opened. Nothing changes for apps without the pause
  menu.

## [0.13.2] - 2026-12-03

### Added

- `SettingsPlugin`: loads and saves the pause menu settings of a world (#65).
  - `SettingsPlugin::with_world(name)` applies
    `worlds/{name}/settings.json` to `PlayerConfig`, `WorldConfig`,
    `ChunkManager` and `SfxConfig` in `Startup`, after `world.toml` is loaded
    and before `spawn_player`, and writes the file on `SaveSettingsRequest`.
    Opt-in; no bundle adds it. It works without `PauseMenuPlugin`.
  - `SettingsSystems::{Load, Save}`, `SettingsFile` (the path, replaceable),
    `load_settings_system` and `save_settings_system`.
  - `PersistedSettings::apply`, `capture`, `load_distance`, `save_to` and
    `load_from`; `RENDER_DISTANCE_STEP` and `RENDER_DISTANCE_UNLOAD_MARGIN`,
    the conversions the menu uses.
  - A missing or unreadable file changes nothing. Saved values are limited to
    the menu ranges. A saved render distance equal to the configured load
    distance leaves the configured unload distance as it is.

- Optional rule that keeps the player out of chunks that are not loaded yet
  (#66).
  - `PlayerMovementConfig::wait_for_chunks`, default `false`. When set,
    `player_move` drops the translation of a frame that would put the player
    where a chunk is missing; the player moves again once the chunks arrive.
    It applies to free flight and to grounded mode, where it also keeps
    gravity from building up while the player waits.
  - `player_chunks_loaded(position, &ChunkManager) -> bool`: whether every
    chunk the player capsule can touch at a position is loaded.
  - `ViewerPosition` stays on the player while it waits, so the missing
    chunks are requested. The option needs a chunk source that loads every
    requested chunk, like `GeneratorPlugin`.
  - Source compatibility: `PlayerMovementConfig` has one more public field. A
    struct literal that lists every field without `..default()` needs the
    new one.
- The player keeps `ViewerPosition` on itself from the spawn on (#63).
  - `spawn_player` writes the spawn position to `ViewerPosition` when the
    resource exists.
  - `player_sync_viewer` copies the player's position to `ViewerPosition`.
    `PlayerPlugin` runs it every frame in `PlayerSystems`, after
    `player_resolve_collision` and before the streaming system, also while
    the cursor is free or a menu is open.
  - Before, only `player_move` wrote it, and only on frames where the cursor
    was captured and no menu was open: with a spawn farther from the origin
    than the load distance, the terrain around the player did not load until
    the first click.
  - A game that points `ViewerPosition` somewhere else while a `Player`
    exists (a spectator camera, for example) must write it after
    `PlayerSystems`, or not add `player_sync_viewer`.





### Changed

- The field of view buttons of the settings menu also write
  `PlayerConfig::fov_degrees`, not only the camera projection (#65), so the
  configured value is the one place to read the current field of view.

- A chunk entity has its `Transform` from the moment the generator or the
  persistence restore creates it, not from its first mesh (#64). The value is
  the one the mesher already wrote: `chunk_origin(coord)`.
  `player_resolve_collision` reads that component, so the player now collides
  with a chunk before it is meshed, in apps without `MeshPlugin`, and in
  chunks whose mesh is empty because neighbors hide every face. A system that
  used `Without<Transform>` to find unmeshed chunks should use
  `Without<ChunkRendered>`.

### Fixed

- `PlayerPlugin` registers the `SfxRequest` message that
  `player_footstep_system` writes (#70). An app that added `PlayerPlugin`
  without `SfxPlugin` or `PauseMenuPlugin` panicked on the first update with
  "Message not initialized", also when the player never walked.





- `SfxPlugin` registers the `VoxelBroken` and `VoxelPlaced` messages its
  systems read (#62). An app that added `SfxPlugin` without `MiningPlugin` or
  `PlacementPlugin` panicked on the first update with "Message not
  initialized". Apps that add those plugins are not affected.

## [0.13.1] - 2026-12-03

### Added

- Terrain materials defined by the game and assigned per voxel type (#27).
  - `VoxelType::material() -> TerrainMaterialId`, defaulted to
    `TerrainMaterialId::DEFAULT`, so existing palettes compile and render as
    before.
  - `TerrainMaterials` resource (initialized by `RenderPlugin<V>`):
    `register(id, Handle<M>)` for any Bevy `Material`, `unregister`,
    `contains`, `ids`, `is_empty`. The framework does not interpret a
    material; it only routes faces to it.
  - The mesh system draws the faces of each registered material present in a
    chunk with a child entity of the chunk marked `ChunkMaterialSection`.
    Faces of an id with nothing registered stay in the chunk's own mesh.
    Changing the registry at runtime rebuilds the loaded chunks.
  - `generate_chunk_material_meshes(chunk, neighbors, step)`: one mesh per
    material with visible faces.
  - `terrain_materials_changed_system`, added by `MeshPlugin<V>`.
  - `examples/terrain_materials.rs`.
  - Cost: one more mesh and draw call per registered material present in a
    chunk.

- Optional chamfer on the convex exposed edges of the terrain (#28).
  - `MeshConfig { edge_chamfer: Option<f32> }` resource, initialized by
    `MeshPlugin<V>` with `None` (sharp edges, as before). The width is a
    fraction of the voxel, clamped to `0.5`.
  - Visual only: collision, raycasts, mining and saved chunks do not change.
    Only solid, opaque voxels are chamfered; flat seams stay merged. Chamfer
    facets have their own normal. Only LOD 0 is chamfered.
  - `generate_chunk_material_meshes_with_config(chunk, neighbors, step,
    &config)` and `mesh_config_changed_system`, which rebuilds the loaded
    chunks when the config changes.
  - `examples/terrain_materials.rs` accepts `--chamfer <width>`.
  - Cost: 4 vertices per chamfered side of a quad, 4 per convex corner and 3
    per chamfer that ends against another voxel.

- Record of the voxel faces uncovered by edits since generation (#29).
  - `Chunk::exposed_faces`, `set_exposed_faces`, `has_exposed_faces` and
    `clear_exposed_faces`: one bit per face of each voxel.
  - `record_voxel_edit`, called by `set_voxel_at`, `tick_mining`, the mining
    input adapter and `try_place_voxel`: removing a voxel marks the faces of
    its neighbors that looked at it, across chunk borders too; filling a cell
    covers them again.
  - `ATTRIBUTE_FACE_EXPOSED` vertex attribute (`Float32`, `1.0` on exposed
    faces) on every terrain mesh, for a game material to read. Built-in
    materials ignore it.
  - The record is saved with the chunk in an optional `XFAC` section at the
    end of the chunk file. Chunks without exposed faces are written as
    before and older saves load unchanged.

### Changed

- Terrain meshes have one more vertex attribute (`ATTRIBUTE_FACE_EXPOSED`,
  4 bytes per vertex), and a face exposed by an edit does not merge with an
  original face.
- `set_voxel_at` also writes `ChunkModified` for a neighbor chunk when the
  edit changes that chunk's exposed-face record.
- Chunk files of chunks with exposed faces are 4 100 bytes longer. A 0.13
  reader ignores the extra section.
- `chunk_mesh_system` has four more system parameters. A chunk whose faces
  all belong to registered terrain materials has `ChunkRendered`, `Transform`
  and `Visibility` but no `Mesh3d` of its own; code that looks for chunk
  meshes should also read `ChunkMaterialSection` entities. Nothing changes
  while `TerrainMaterials` is empty.

### Fixed

- Baked ambient occlusion on chunk meshes was sampled on the wrong side of
  three of the four corners of every quad, and at the wrong depth on faces
  that look towards −X, −Y and −Z. A voxel beside a face now darkens the two
  vertices on that edge, and a voxel diagonal to a face darkens the vertex at
  that corner. Chunks look different (corner shading is more even); no API
  changes.

## [0.13.0] - 2026-12-02

### Added

- `automation` cargo feature (off by default) with `AutomationPlugin`
  (Convenience): scripted test steps, screenshots and remote control, so a
  running game can be driven and inspected without a person at the keyboard.
  - The plugin is inert unless added with `AutomationPlugin::enabled(config)`.
    The framework never enables it from arguments or the environment; a game
    exposes its own flag. `AutomationPlugin::disabled()` adds nothing.
  - `AutomationScript` / `AutomationStep`: a JSON array of steps
    (`wait_frames`, `wait_until`, `key`, `ui_activate`, `ui_list`,
    `camera_teleport`, `camera_look_at`, `screenshot`, `quit`), with
    `AutomationCondition` (`world_ready`, `ui_visible`, `ui_hidden`),
    `UiTarget` (text, id or entity) and `KeyAction`. A failed step stops the
    script, writes `report.json` and exits with an error status.
  - `AutomationConfig::with_remote(port)` serves the Bevy Remote Protocol on
    `127.0.0.1` only, with the extra methods `voxel.status`, `voxel.ui_list`
    and `voxel.run`.
  - Output (screenshots, UI lists, the report) goes to `./automation` by
    default.
- `AutomationId` component, available without the feature: a stable name a
  game can attach to its UI elements so scripts do not depend on visible text.
- `examples/basic_world` accepts `--automation <script.json>` and
  `--automation-remote <port>` when built with the feature, and
  `examples/automation/pause_menu.json` is a sample script.
- `PitchedSfxRequest` message: a sound-effect request with a playback-speed
  multiplier (`PitchedSfxRequest::new(event, pitch)`, `.at(position)`).
  `SfxPlugin` and `DefaultAudioPlugin` register it and `DefaultAudioPlugin`
  plays it like an `SfxRequest` for the same event, at that speed. Invalid
  values (NaN, infinite, zero, negative) play at normal speed; others are
  clamped to `0.1..=8.0`. `SfxRequest` is unchanged.
- `SfxFilter` resource: a global low-pass filter for the sound effects played
  by `DefaultAudioPlugin`, off by default. Set `low_pass_hz` to muffle sounds
  and back to `None` to stop. The filter is chosen when a sound starts; sounds
  started while it is on follow later cutoff changes. Invalid cutoffs mean "no
  filter". It needs Bevy's `AudioPlugin` and `AssetPlugin`. No dependency was
  added: the filter runs inside this crate on Bevy's decoded audio.
- `HotbarSlotStyle` resource for `HotbarUiPlugin`: `border_width`,
  `border_color`, `selected_border_width`, `selected_border_color` and
  `empty_slot_alpha`. The defaults are the values that used to be hardcoded
  (2 px, `[0.6, 0.6, 0.6, 0.6]`, no fading), so nothing changes until a game
  inserts its own style. Empty slots are only known, and so only faded, when
  `HotbarContentPlugin<I>` is added; the selected slot is never faded. The
  style is a separate resource so existing `HotbarUiConfig { .. }` literals
  keep compiling.
- `HotbarPickupPulse { scale, duration }` resource for
  `HotbarContentPlugin<I>`: an optional brief scale pulse on the hotbar slot
  that received an item reported by `ItemPickedUp<I>`. Disabled by default;
  the pulse is visual only and does not move the row layout.
  `HotbarContentPlugin<I>` now registers the `ItemPickedUp<I>` message.
- Crosshair shapes and an in-reach state for `CrosshairPlugin`, as new
  resources next to `CrosshairConfig`. Their defaults keep the four-arm
  cross from `CrosshairConfig`, in every state.
  - `CrosshairShape`: `Cross`, `Dot`, `Diamond` (outline) or
    `Image(Handle<Image>)`.
  - `CrosshairStyle`: `shape`, `color`, `size`, `gap` and `thickness`, with
    the `dot`, `diamond` and `image` constructors.
  - `CrosshairStyles`: an optional `idle` and an optional `targeting` style.
    `None` for `idle` draws the cross from `CrosshairConfig`; `None` for
    `targeting` shows the idle look. The crosshair is redrawn when the
    resource or the state changes.
  - `CrosshairTarget` resource: `Idle` (default) or `Targeting`. The game
    publishes it, and any system can read it.
  - `CrosshairSystems`: `Publish` and `Render` sets in `Update`, so a state
    written in `Publish` is drawn in the same frame.
  - `CrosshairTargetPlugin<V>`, opt-in and not part of `UiPlugin`: publishes
    `CrosshairTarget` from a `Camera3d` raycast with `crosshair_target_system`.
    A voxel counts when it is within `CrosshairReach::max_distance` (default
    `6.0`) and `ToolStats::tool_level` satisfies its `mining_level`.
- Camera response to movement for `PlayerPlugin<V>` (#32): the
  `CameraResponseConfig` resource with `enabled` (default `true`),
  `fov_boost_degrees`, `lean_degrees`, `smoothing_seconds` (all default `0.0`)
  and `reference_speed` (default `None`, meaning `Player::speed`). The field
  of view widens with speed and the camera leans toward sideways movement. The
  default is neutral: the camera's `Transform` and `Projection` are not
  touched until a game sets an amount.
  - The boost composes with the field of view held by the `Projection`; a
    value written by something else (the settings menu) becomes the new base.
  - The lean is removed before `player_look` and applied after collision, so
    the player's own orientation, movement axes, collision capsule and snap
    roll are unaffected.
  - While the pause menu is open, or with `enabled: false`, the camera is back
    at its base field of view and orientation.
  - `CameraResponse` component (inserted on the player when the response is
    first active) with `fov_boost_radians()`, `lean_radians()` and
    `base_fov_radians()`.
  - Systems `camera_response_restore` and `camera_response_apply`, in
    `PlayerSystems`, public for games that register the player systems by
    hand.
- `SkyboxMode::Static(StaticSkyConfig)`: an author-defined static sky made of
  a background color and layers of unlit figures. The default mode is still
  the starfield, and the `Starfield` and `Color` modes are unchanged.
  - `StaticSkyConfig`: `background`, `radius` (default `900.0`), `seed`,
    `follow_viewer` (default `true`: the sky stays centered on
    `ViewerPosition`) and `layers`; `StaticSkyConfig::color` and
    `StaticSkyConfig::from_starfield`.
  - `SkyLayer`: `shape` (`SkyShape::Cube`, `Quad`, `Diamond` or a game
    `Mesh` handle), `count`, `size` (`SkyRange`), weighted `colors`,
    `placement` (`SkyPlacement::Even` or `Scattered`), `region` (`SkyRegion`:
    full sphere, band or cap), `orientation` (`SkyOrientation`) and optional
    `animation` (`SkyTwinkle`: amplitude, period range, groups).
  - Pure, deterministic layout functions seeded with `noise::hash3`:
    `generate_sky_layer`, `generate_sky_layout`, `pick_weighted_index`,
    `sky_twinkle_timing`, `sky_brightness`, and `sky_diamond_mesh`.
  - `SkyFollowViewer` marker for a `SkyboxRoot` that follows the viewer.
- `AmbientParticlesPlugin` (Default Implementation, module `particles`, not
  part of any bundle): a pool of small unlit particles kept in a sphere around
  `ViewerPosition`. They have no gravity and no lifetime; a particle that
  leaves the volume is recycled on the opposite side, so the field streams
  past a moving viewer.
  - `AmbientParticlesConfig`: `enabled` (true), `count` (96), `volume_radius`
    (24), `size_range` ((0.03, 0.08)), `color` (white), `shape`
    (`AmbientParticleShape`: `Cube`, `Sphere` or `Custom(Handle<Mesh>)`),
    `edge_fade` (0.25), `drift_speed` (0) and `seed` (0). Runtime changes are
    applied on the next frame.
  - `AmbientParticle` marker component, `AmbientParticleAssets` (the shared
    mesh and material handles) and the `AmbientParticleSystems` set in
    `PostUpdate`.
  - `ambient_particle_state` and `ambient_particle_size`: the placement rule
    as pure, deterministic functions, with `AmbientParticleState` as result.
- `lighting` module with three explicit Default Implementation plugins. No
  bundle adds them and each one does nothing until the game configures it.
  - `SceneLightingPlugin` with the `SceneLightingConfig` resource: an optional
    fixed `sun` (`SunConfig`: `color`, `illuminance`, `direction`,
    `shadows_enabled`), an optional shadowless `fill` light (`FillLightConfig`:
    `color`, `illuminance`, optional `direction`, which defaults to opposing
    the sun) and optional `ambient` values (`AmbientConfig`: `color`,
    `brightness`) written to `GlobalAmbientLight`. The default is all `None`.
    The lights are tagged `SceneSunLight` and `SceneFillLight` and follow the
    resource when it changes. `light_rotation` converts a direction into a
    light rotation.
  - `HeadlampPlugin` with the `Headlamp` component: a spot light child (tagged
    `HeadlampLight`) for the entity the game marks, with `enabled`, `color`,
    `intensity`, `range`, `radius`, `inner_angle`, `outer_angle`,
    `shadows_enabled` and `offset`, and `Headlamp::toggle()`.
  - `PlacedLightsPlugin` with the `PlacedLights` resource (`PlacedLight`
    records keyed by voxel position) and `PlacedLightBudget` (`max_active`,
    default `16`; `max_distance`, default unlimited). Only the nearest records
    in loaded chunks have a point light entity (tagged `PlacedLightSource`).
    A record survives its chunk being unloaded and its light returns when the
    chunk loads again. Helpers: `placed_light_voxel`, `placed_light_chunk`,
    `select_active_lights`.
  - `LightingSystems` system sets (`Scene`, `Headlamp`, `Placed`) in `Update`.
- Custom material sets and per-asteroid composition for `AsteroidGenerator`
  (#42). The generator is now `AsteroidGenerator<V = DefaultVoxel>` and
  implements `ChunkGenerator<V>` for any `V: VoxelType`.
  `AsteroidGenerator::new(config)` is unchanged and, for a given
  configuration, generates the same chunks as before.
  - `AsteroidGenerator::with_materials(config, materials)`: builds the field
    from an `AsteroidMaterials<V>` set.
  - `AsteroidClass<V>`: a kind of asteroid with `weight`, `base`, `minerals`
    and optional `radius_range`. Each asteroid gets one class, chosen from the
    seed in proportion to the weights.
  - `AsteroidMineral<V>`: one ordered rule with `voxel`, `threshold`,
    `seed_offset`, `noise_frequency` (default
    `DEFAULT_MINERAL_NOISE_FREQUENCY`) and `placement`.
  - `MineralPlacement`: `Anywhere` (default) or `RadialBand { min, max }` in
    fractions of the asteroid radius.
  - `AsteroidMaterials<V>`: `classes` and optional `origin_class` to force the
    class of the asteroid at the origin. The `DefaultVoxel` defaults of
    `AsteroidMaterials` and `AsteroidClass` are the built-in distribution.
  - `AsteroidGenerator::materials()` and `asteroid_class(index)` accessors,
    and `WorldConfig::asteroid_config()` to reuse the `world.toml` asteroid
    settings with a custom material set.
- `MiningOverlayPlugin` (Default Implementation, opt-in, not part of the
  bundles): draws a staged progress overlay on the voxel being mined, as its
  own entity with its own mesh and material. It only reads `MiningState`;
  `tick_mining` and `stop_mining` are unchanged, and so are the chunk mesh and
  the chunk material.
  - `MiningOverlayConfig`: `visible` (default `true`), `stages` (default
    empty, so nothing is drawn until the game supplies materials), `mesh`
    (default `None`: a cube one voxel wide) and `scale` (default `1.002`).
  - `MiningOverlayStage`: a `StandardMaterial` handle and an optional mesh
    per stage.
  - `MiningOverlay` component on the overlay entity (`chunk_coord`, `local`,
    `stage`) and the `MiningOverlaySystems` set (`PostUpdate`).
  - `mining_overlay_stage(progress, stage_count)` and
    `mining_overlay_transform(chunk_coord, local, scale)` pure functions, and
    the `update_mining_overlay` system.
- `UiFonts { display, text }` resource: the fonts of the text drawn by
  `LoadingScreenPlugin` (title: `display`), `VoxelHudPlugin`,
  `HotbarContentPlugin<I>` and `PickupNotificationPlugin<I>` (`text`). Each of
  those plugins initializes it with two default handles, so with no font
  configured every text keeps the engine default font. A change to the
  resource at runtime is applied to the text already on screen. The struct is
  `#[non_exhaustive]`; build it with `UiFonts::new(display, text)` or
  `UiFonts::uniform(font)`. It is a separate resource so existing
  `LoadingScreenConfig`, `PickupNotificationConfig`, `HotbarUiConfig`,
  `HudTheme` and `HudStyleOverride` literals keep compiling. The pause menu
  keeps its fonts in `PauseMenuConfig`.
- `HudElementDefinition::font(handle)` and `font_override()`: a font for one
  retained HUD element, which takes precedence over `UiFonts::text`. The
  handle is not serialized and is not part of `HudElementSnapshot`.

### Changed

- `SkyboxMode` has a new variant; an exhaustive `match` on it in a game needs
  an arm for `Static`.
- `DefaultAudioPlugin` initializes `SfxFilter` and registers the
  `PitchedSfxRequest` message. With the filter off and no pitched requests,
  playback is the same as before.
- `AsteroidGenerator` is now `AsteroidGenerator<V: VoxelType = DefaultVoxel>`.
  `AsteroidGenerator::new(config)` and the bare type name keep meaning the
  `DefaultVoxel` generator, and its output for a given config is unchanged.
- `loading_progress_system` reads the `ViewerPosition` resource, which
  `WorldPlugin` provides. `LoadingProgress::total` and
  `WorldLoadingState::expected` are recomputed every frame until the world is
  ready.

### Fixed

- The default crosshair is drawn at the center of the screen. Its four arms
  were positioned from the edges of the full-screen root and appeared at the
  screen corners. The cross has the measures `CrosshairConfig` documents:
  `2 * (gap + size)` wide, with `gap` clear pixels on each side of the center.
- The loading counter could show more chunks loaded than the total (for
  example "4180/4169 chunks"), and `WorldReady` could fire while chunks in the
  load range were still missing. `LoadingProgress::total` was an estimate that
  did not match the chunks the streaming system requests. Both now come from
  one definition of the load range: `total` is the number of chunks whose
  center is within `load_distance` of the viewer, and `loaded` counts only
  those chunks, so it never exceeds `total`. `total` follows the viewer if it
  moves while the world loads. An empty load range is ready at once.

## [0.12.4] - 2026-11-30

### Added

- Pickup notification options for `PickupNotificationPlugin<I>` (feature
  `items`), as new resources next to `PickupNotificationConfig`. Their defaults
  keep the previous behavior: every pickup notifies with a plain line in the
  top-right corner.
  - `PickupNotificationFilter`: `Every` (default), `FirstPerItemType` or
    `OnRequest`.
  - `PickupNotificationSeen<I>`: the item types already announced under
    `FirstPerItemType`, with `contains`, `insert`, `clear`, `len` and
    `is_empty` so a game can restore or reset the record. It is not persisted.
  - `ShowPickupNotification<I>` message: an explicit request for one
    notification, shown under every filter. With `OnRequest` it is how a game
    applies its own rule.
  - `PickupNotificationLayout`: `anchor` (`HudAnchor`), `offset`, optional
    `background`, `padding`, optional `accent_bar`
    (`PickupNotificationAccentBar`) and optional `label` line
    (`PickupNotificationLabel`). Placement follows the resource when it
    changes.

## [0.12.3] - 2026-11-29

### Added

- `PauseMenuTheme` resource for `PauseMenuPlugin`: the overlay color, a
  centered panel (`panel` background, `panel_width`, `panel_padding`), the
  `header`, `text` and `label` colors, `button` and `secondary_button` colors
  per interaction state (`ButtonColors`: `normal`, `hovered`, `pressed`,
  `text`), and `corner_radius` for the panel and the buttons. It applies to
  the pause menu and its settings submenu. The default reproduces the previous
  look.
- `LoadingScreenTheme` resource for `LoadingScreenPlugin`: `bar_color` and
  `bar_background` for the progress bar. The default reproduces the previous
  colors.

### Changed

- The title and controls of the pause menu and of its settings submenu are now
  children of a panel entity between them and the full-screen overlay. With
  the default theme the panel is invisible and the layout is the same.

## [0.12.2] - 2026-11-29

### Added

- `PlayerMovementConfig` resource (initialized by `PlayerPlugin`):
  `acceleration` and `deceleration` set how quickly the player's velocity
  approaches its target and zero. The defaults (12 and 7) are the values that
  were built in, so movement is unchanged unless a game overrides them.
- `PlayerImpact { position, normal, speed }` message, written by
  `player_resolve_collision` when the player's speed into a surface rises
  above `PlayerMovementConfig::impact_speed_threshold` (default 1.0 units per
  second; `f32::INFINITY` disables it). It is reported once per hit, not on
  every frame of contact.

## [0.12.1] - 2026-11-29

### Added

- `DropVisualConfig` resource for `DropVisualPlugin`: optional idle motion for
  the default drop visuals, with `spin_rad_per_sec`, `bob_amplitude` and
  `bob_period`. The default is no motion and leaves the plugin's behavior
  unchanged. With motion enabled, a drop's cube is spawned as a child entity
  marked with the new `DropVisual` component and only that child's local
  transform is animated, so the drop's own `Transform`, attraction and pickup
  are unaffected. Drops do not move in unison.

## [0.12.0] - 2026-11-28

### Upgrading from 0.11.0

- Meshes for a freshly loaded region are built over several frames (64 per
  frame by default) instead of all in the frame the chunks arrive. Insert
  `ChunkMeshBudget::UNLIMITED` to keep the old one-frame behavior, or
  `ChunkMeshBudget::new(n)` to tune it.
- `WorldReady` arrives later than before: after the initial region is loaded
  and its meshes are built. `LoadingProgress::progress` can be `1.0` for a few
  frames first. Code that hides a loading screen on `WorldReady` needs no
  change.

### Added

- `ChunkMeshBudget` resource: bounds how many chunk meshes
  `chunk_mesh_system` builds per frame (default 64). Requests beyond the
  budget wait in the new `PendingChunkMeshes` resource and are processed on
  the following frames, nearest to the viewer first. `MeshPlugin` installs
  both. `ChunkMeshBudget::UNLIMITED` restores the previous behavior.
- `MeshSystems` system set with the chunk meshing systems, to order game
  systems after this frame's meshing.

### Changed

- Loading a region no longer builds every mesh in one frame. In a headless
  measurement of the initial load of a solid terrain world (4,224 chunks,
  dev profile) the longest frame went from about 800 ms to about 54 ms, and
  the time until every mesh existed went from 2.4 s to 3.5 s. Terrain now
  appears from the viewer outward over a few frames.
- `WorldReady` is emitted once the initial region is loaded **and** no chunk
  is waiting for its mesh, so a loading screen no longer disappears while
  terrain is still popping in. `LoadingProgress` is unchanged.
- `chunk_mesh_system` merges repeated requests for the same chunk in a frame,
  keeps requests that arrive before the chunk material exists (they used to
  be dropped), and no longer gathers neighbour borders for all-air chunks.

## [0.11.0] - 2026-11-28

Version 0.10.5 was prepared but never published; its changes ship here.

### Upgrading from 0.10.4

- Chunk persistence writes only chunks whose voxels or state bytes changed.
  Terrain nobody edited is no longer saved, so it follows later generator or
  seed changes. Existing save directories keep working.
- A saved chunk is restored on a background task and becomes available a
  frame or more after its `ChunkLoadRequest`, like a generated one.
- Code that writes the public `Chunk::states` array directly must call
  `Chunk::mark_dirty()` (or use `Chunk::set_state`) for the change to be saved.
- With `PauseMenuPlugin` installed, Escape is handled by the pause menu only;
  `player_cursor_system` no longer releases the cursor or closes the window on
  Escape in that setup.
- `mob_despawn_system` measures the distance to the nearest `Player`.
- Example texture files were renamed (see Changed).

### Added

- `MobKind` component and `MobRegistry` resource (initialized by
  `MobPlugin`): named mob types backed by `MobConfig`.
  `MobRegistry::register_variant` derives a new type from an existing one
  (`MobRegistryError::UnknownBase` when the base is missing), and
  `spawn_mob_kind` spawns a registered type with its `MobKind` attached.
- `MobSpawnerPlugin<V>` (Gameplay) and `MobSpawnRules`: rule-driven mob
  spawning around every `Player`. A `SpawnRule` picks a registered kind, a
  weight, a distance ring (`SpawnRing`), a `TimeWindow` (`Any`, `Day`, `Night`
  or a `Range` that may wrap midnight, read from `DayCycleConfig`), a
  `SpawnPlacement` (`Ground` or `Air`), a per-player cap, an optional zone
  predicate over `SpawnContext`, and `despawn_outside_window` (mobs carry
  `DespawnOutsideWindow` and disappear when their window ends). Spawning is
  deterministic for a given `MobSpawnRules::seed`.
- `Chunk::is_dirty`, `Chunk::mark_clean` and `Chunk::mark_dirty`: a chunk now
  tracks whether its voxels or state bytes changed since it was generated,
  restored or last saved. `Chunk::set` and `Chunk::set_state` set the flag
  when they change a value.
- `PlayerSystems`: a system set with every `Update` system `PlayerPlugin`
  adds, so a game can gate the player on its own state or order it against
  its systems with `configure_sets` instead of registering the systems by
  hand.
- Ship the SIL Open Font License 1.1 text (`src/ui/OFL-NotoSans.txt`) for the
  embedded Noto Sans fonts.
- Add `assets/CREDITS.md` documenting the provenance of example assets.

### Changed

- Chunk persistence saves only chunks with unsaved changes. Before, every
  `ChunkModified` message wrote the chunk (including the ones sent for a
  first mesh, a neighbour border or a LOD change) and every unloaded chunk
  was written, so a session saved all the terrain it streamed through.
  `chunk_autosave_system` and `chunk_despawn_system` now skip clean chunks,
  and a chunk restored from disk is not written back. Existing save
  directories keep working; untouched terrain already on disk is still
  restored from its file.
- Saved chunks are restored on the generator's background task instead of in
  the `Update` schedule, so loading a saved world no longer blocks frames on
  file reads. A restored chunk now becomes available a frame or more after
  its `ChunkLoadRequest`, like a generated one. Without a
  `GeneratorResource` the restore still happens immediately.
- Direct writes to the public `Chunk::states` array are not tracked; call
  `Chunk::mark_dirty()` after them or use `Chunk::set_state`.
- The `minetest` example spawns mobs through `MobSpawnerPlugin` rules (red
  slimes by day, faster purple ones at night that vanish at dawn) instead of
  five mobs at fixed coordinates.
- Mobs now despawn by distance to the *nearest* `Player`. With one player
  nothing changes; with several, mobs used to never despawn by distance.
- `lod_update_system` looks up a chunk's coordinate through its
  `ChunkCoordComp` instead of scanning every loaded chunk each time a chunk
  changes LOD level (falls back to the scan for entities without one).
- `DayCyclePlugin` now drives `GlobalAmbientLight::brightness` from
  `DayCycleConfig::night_ambient` (sun below the horizon) to `day_ambient`
  (noon), as documented. `day_ambient` was previously ignored, so scenes
  using the plugin kept Bevy's default ambient brightness (`80`). With the
  default config the ambient light is now `200`–`800`; lower both fields to
  keep the old look.
- Replace the example block textures with original, procedurally generated
  ones (`scripts/generate-example-textures.py`). The previous textures were
  third-party files without a license and are no longer distributed. Example
  texture files were renamed: `grass_block_top` → `grass_top`, `oak_log` →
  `wood_log`, `oak_leaves` → `leaves`, `water_still` → `water`,
  `amethyst_block` → `crystal`, `emerald_ore` → `rare_ore`.

### Fixed

- `PlayerPlugin` and `PauseMenuPlugin` can now be used together, as both
  bundled examples already did. With the pause menu installed,
  `player_cursor_system` leaves Escape to the menu: pressing Escape with a
  free cursor (before the first click, or after the window lost focus) used
  to open the menu and close the window in the same frame. The cursor system
  also ignores clicks while a menu is open, so it never captures the cursor
  from a menu click when registered without a pause run condition (only
  Resume captures it).
- The pause menu releases and captures only the primary window's cursor, and
  resuming no longer captures the cursor of an unfocused window.
- `world_to_local_coord` no longer returns an out-of-range local index (`16`)
  for positions a tiny distance below a chunk edge (for example `x = -1e-7`).
  In release builds this could panic or read/write the wrong voxel through
  `get_voxel_at` / `set_voxel_at`.
- `resolve_sphere_collision` and `resolve_capsule_collision` no longer push a
  body too far when it rests on the edge or corner between voxels (the push
  was counted once per overlapped voxel: 2x on edges, 4x on corners). Mobs
  no longer pop upward when walking along block edges.
- The pause menu's mouse sensitivity buttons now apply to the live player
  immediately. They only changed `PlayerConfig`, which is copied into
  `Player::sensitivity` at spawn, so the new value took effect only after a
  restart.
- `DayCyclePlugin` no longer turns the sun and sky into `NaN` when
  `DayCycleConfig::day_length_secs` is `0` or negative (the clock now stays
  frozen), and a negative `time_of_day` set by a game wraps into `[0, 1)`.
- Mob physics no longer teleports mobs: `mob_physics_system` added the
  corrected capsule *position* returned by `resolve_capsule_collision` to the
  mob's translation instead of the push-out offset.
- A mob resting on the ground now reports `Mob::on_ground == true` on every
  frame (it used to alternate between grounded and falling). Grounded mobs use
  a short downward probe and snap onto the floor.
- Mobs no longer hang on walls or sink into the floor: mob physics resolves
  horizontal and vertical motion separately and in substeps shorter than the
  capsule radius, and falling speed is capped at 40 m/s.
- Mobs with gravity are frozen while the chunk under their feet is not
  loaded, instead of falling through terrain that is still streaming in (the
  same rule the player follows). Zero-gravity mobs are unaffected.

## [0.10.4] - 2026-11-22

### Added

- Optional HotbarContentPlugin<I> renders inventory slot icons, every stack count,
  and the selected item name. ItemIconPalette<I> supports explicit material-color
  associations through VoxelType::color(), with a generic fallback symbol.
- Native hotbar_icons example and consumer guide, including 14-slot navigation.

### Changed

- Hotbar UI reserves horizontal margins and shrinks square slots to fit one row.
  Content mode caps slots at 50px. Selection renders from HotbarState, including
  direct programmatic changes. Legacy slot-only use and inventory rules remain.

## [0.10.3] - 2026-11-19

### Added

- Optional `DropVisualPlugin<I>` renders positioned collectible drops as shared,
  unlit item-colored cubes. Added a graphical drops example and consumer guide.

### Fixed

- Drop lifetime advances with zero or multiple collectors and without Transform.
  Pickup and expiry remove the visual with the drop; partial pickup retains it.

## [0.10.2] - 2026-11-19

### Fixed

- Every neighbor in the mining input adapter's 2×2 face patch now respects its
  own mining level. Insufficient tools leave protected neighbors intact without
  VoxelBroken messages or item drops. Reach, patch shape, timing, and other
  mining rules remain unchanged.

## [0.10.0] - 2026-11-16

### Fixed

- Vertex-colored terrain now uses an opaque fallback material, restoring depth
  writes for solid voxels instead of forcing all chunks through alpha blending.
  Air remains absent geometry; texture-array rendering is unchanged.

### Migration

- `ChunkMaterialConfig` now has an `alpha_mode` field defaulting to
  `AlphaMode::Opaque`. Fully specified literals must add the field or use
  `..Default::default()`.
- Custom palettes requiring the previous blended fallback must explicitly select
  `AlphaMode::Blend`. This remains a shared chunk policy without separate
  opaque/translucent geometry or per-triangle sorting.

## [0.9.1] - 2026-11-11

### Fixed

- Spawn item drops at the broken voxel's world position and integrate their
  velocity so nearby drops move toward the collector.
- Keep unaccepted drops when the inventory is full, preserve partial-pickup
  remainders, and report only the quantity actually collected.

## [0.9.0] - 2026-11-09

### Migration

- Native players start with a visible, free cursor and require a focused click
  to activate control. Focus return alone does not recapture the cursor.
- `spawn_player` no longer takes a cursor query. `player_look` and `player_move`
  now take a primary-window query; `player_cursor_system` queries the primary
  window and its focus. Registration through Bevy `add_systems` is unchanged;
  consumers invoking the functions directly must update their arguments.

### Fixed

- Player spawning leaves the cursor free until a focused click. Focus loss
  releases capture; native look and movement require a focused, captured primary
  window. Inactive mouse motion is discarded and residual movement is stopped.
  Headless synthetic input remains supported. `player_input_active` exposes the
  ownership condition, and `player_focus` demonstrates native diagnostics.

## [0.8.1] - 2026-10-22

Candidate preparation only; this entry does not announce publication or a tag.
Readiness requires the exact-candidate feature matrix, Rust 1.89.0, targeted
Windows inventory-persistence, documentation, package, and clean-preflight gates.

### Added

- Optional `Container::try_exchange_atomic` and neutral, non-exhaustive
  `ContainerExchangeError`, re-exported through items and the prelude, preserve
  legacy implementors without new bounds or mandatory methods.
- Pinned optional `tempfile =3.27.0`, enabled only by `items`, supports sibling
  temporary-file inventory saves. Exact-toolchain compatibility remains part
  of candidate verification, not an inference from the pin.
- Targeted Windows inventory-persistence CI and expanded exact Rust 1.89.0
  checks complement the existing Linux feature matrix.

### Fixed

- Recipe inputs/outputs now aggregate equal items in first-occurrence order
  with checked quantities; zero entries and empty recipes are supported,
  sentinel items and overflowing recipes are rejected, and `can_craft`
  remains ingredients-only.
- Built-in inventory crafting stages consumption before production, using
  freed capacity and committing only complete exchanges. Inventory validation,
  bounded `add` leftovers, and defensive saturated counting prevent invalid
  layouts and per-item quantity overflow without adding gameplay stack limits.
- Legacy custom-container crafting checks actual operation returns and stops
  on failure. Its conservative fallback remains non-atomic and may partially
  mutate; all-or-nothing behavior requires the optional atomic hook.
- Inventory JSON saves validate the source and replace through a synced sibling
  temporary file without truncating the previous save on pre-replacement
  failure. Existing permissions and followed symlinks are preserved; dangling,
  non-regular, read-only, and Unix multiply hard-linked targets are rejected.
  This is whole-file atomic visibility, not universal power-cut durability or
  preservation of ownership, ACLs, and extended attributes.
- Inventory loads reject capacity/slot-length mismatches and aggregate overflow,
  normalize zero/unknown/empty entries at their original indexes, and preserve
  holes and valid duplicate stacks. Signatures and JSON schema are unchanged.

Only crafting, inventory, and inventory persistence are changed; there are no
mobs/navigation, chunk/world/spawn, HUD/stats/effects saving, or other game-feature
changes, and no automatic integration or publication.

## [0.8.0] - 2026-09-11

### Added

- `VoxelHudPlugin` adds an explicit, non-generic retained HUD renderer backed by
  author-defined `HudRegistry` definitions and screen-ready `HudValueSet`
  values.
- Text, continuous bar, icon, and bounded repeated-segment presentations support
  nine screen anchors, deterministic ordering, a default theme, and narrow
  per-element style overrides.
- `HudSystemSet::Publish` provides a same-frame publication boundary, while
  compatible fallbacks and transition-deduplicated `HudDiagnostic` messages
  keep missing, mismatched, invalid, or unavailable-asset inputs non-panicking.
- Deterministic registry/value snapshots, a feature-independent headless `hud`
  example, and migration guidance document inspection, coexistence with
  `UiPlugin`, and element-by-element replacement of custom overlays.
- The HUD remains an additive, explicit Default Implementation choice: it is
  not included in `UiPlugin`, `VoxelCorePlugin`, or `VoxelPlugin`, requires no
  new Cargo feature, and adds no vertical presets, automatic domain bridges or
  player discovery, gameplay rules, persistence, or JSON/config DSL.

### Fixed

- Corrected the advertised Rust MSRV from 1.85 to **1.89**, required by Bevy
  and `bevy_ecs` 0.18.1; default and no-default library checks pass on Rust 1.89.0.
- HUD images now recover after successful same-path reloads and enter a safe
  state after failed reloads without requiring values to be republished.

## [0.7.0] - 2026-09-06

### Added

- `VoxelEffectsPlugin`, `EffectRegistry`, `EffectDefinition`,
  `ActiveEffectSet`, and `EffectInstance` add a horizontal author-defined
  effects layer without framework presets, potion semantics, or player-specific
  behavior.
- `EffectApplied`, `EffectExpired`, `apply_effect`, `apply_effect_instance`,
  and `tick_effects` provide optional Bevy-message helpers for systems that need
  to react to effect lifecycle changes.
- Effect definitions and active effect sets expose deterministic serializable
  snapshots for documentation, tooling, manifests, and AI inspection.
- Active effects now expose read-side helpers for active state, stacks,
  remaining seconds, and remaining duration ratio.
- `examples/effect_definitions.rs` demonstrates a headless author-defined
  effects setup using `MinimalPlugins`.

## [0.6.0] - 2026-09-05

### Added

- `VoxelStatsPlugin`, `StatRegistry`, `StatDefinition`, and `StatSet` add a
  horizontal stats layer where game authors define runtime values such as
  oxygen, mana, hunger, hull integrity, or any other stat without framework
  presets or fixed body schemas.
- `StatChanged` plus `set_stat`, `add_stat`, `drain_stat`, and `fill_stat`
  provide optional Bevy-message helpers for systems that need to react to
  author-defined stat value changes.
- `StatSet` can now be attached to entities as a Bevy component, while still
  working as the global stats resource initialized by `VoxelStatsPlugin`.
- `StatSet::from_registry(&registry)` creates a runtime set initialized from
  registered defaults for entity-local or global stat values.
- `StatDefinition::span()` plus `StatSet::normalized`,
  `is_at_or_below`, `is_at_or_above`, `is_at_or_below_percent`, and
  `is_at_or_above_percent` add generic read-side ergonomics for UI, rules, and
  effects authored outside the framework.
- Stat definitions and runtime values expose deterministic serializable
  snapshots for documentation, tooling, manifests, and AI inspection.
- `examples/stats_definitions.rs` demonstrates a headless author-defined stats
  setup using `MinimalPlugins` and `StatChanged` readers.

## [0.5.0] - 2026-09-05

### Added

- `VoxelContentPlugin<V>` and the `content` module: an author-defined block
  registry with `BlockDefinition`, `BlockRegistry`, `ContentId`,
  `ContentValue`, and `BlockEngineProperties`. This starts the 0.5 gameplay
  definition layer without shipping game presets or fixed gameplay categories.
- With the `items` feature, `ItemContentPlugin<I>`,
  `BlockDropContentPlugin<I>`, `ItemDefinition`, `ItemRegistry`,
  `BlockDropDefinition`, `BlockDropRegistry`, and `DropCount` extend the same
  author-defined content model to items and block drops.
- Content definitions now include typed attribute helpers, registry
  `require(...)` methods, and block-drop validation helpers so setup code can
  fail loudly when author-defined ids or item references are wrong.
- `DropTable` now supports multiple runtime drop entries per voxel byte and
  probabilistic drop entries, plus a bridge from author-defined
  `BlockDropRegistry` definitions into the runtime table consumed by
  `DropsPlugin`.
- Block, item, and drop registries now expose deterministic serializable
  `snapshot()` outputs for documentation, tooling, manifests, and AI
  inspection.

### Changed

- `VoxelBroken` now carries the destroyed voxel's real `voxel_byte`, and
  `DropsPlugin` uses that value instead of deriving a pseudo-byte from local
  coordinates.
- `world.json` drop override entries now include a `chance` field while
  retaining backward-compatible deserialization for older entries that omit it.

## [0.4.0] - 2026-09-04

### Added

- Documented 0.4 stability expectations, known limitations, and AI-assistant entrypoints.
- `RollMode::Snap` for animated 90° Q/E roll, configurable duration and easing
  via `PlayerConfig`. Default remains `RollMode::Continuous` (no behavior change
  for existing consumers).
- `PlayerMode::FreeFlightAnchored` for Minecraft-creative-style FPS camera
  movement: world-space yaw around a switchable world-axis anchor
  (`Player::anchor_up`, initialized to the nearest signed world axis at spawn),
  pitch clamped to ±89°, and a level horizon. Q/E switch the anchor using the
  snap-roll animation (`snap_roll_duration_secs` / `snap_roll_easing`).

### Changed
- Player movement configuration now uses explicit complete modes:
  `FreeFlightSixDof { roll_mode }`, `FreeFlightAnchored`, and `Grounded`.
  The separate `LookMode` and `PlayerConfig::roll_mode` settings were removed;
  roll behavior is part of the 6DOF mode.
- `RollMode::Snap` semantics: Q/E now animates to the next **world-aligned**
  up candidate (a click-to-orient feel) instead of a fixed ±90°
  relative to the orientation at press time — correcting the horizon drift
  that 6DOF mouse look accumulates. Candidates are the 6 signed world axes
  projected perpendicular to the view: near-axis views give exactly 4 stops,
  diagonal views up to 6. Cancel-and-restart retargeting is lattice-aware.
  No API change; `RollMode::Continuous` untouched. Locked by
  `openspec/specs/player/spec.md` (v2). `examples/basic_world` now showcases
  `RollMode::Snap`.
- Default `PlayerConfig::snap_roll_duration_secs` raised from `0.18` to `0.5`
  after playtest feedback (snappier felt too abrupt).
- Project license changed from MIT to LGPL-3.0-or-later.
- `DefaultVoxel` now overrides `VoxelType::hardness()` and `mining_level()`
  per variant (`Air = 0.0/0`, `Rock = 3.0/1`, `IronOre = 4.0/2`,
  `SiliconCrystal = 2.5/1`, `RareMineral = 5.0/2`) instead of inheriting the
  trait defaults (`1.0/0`). Behavior change for any consumer that mined
  `DefaultVoxel` blocks at the previous uniform `1.5 s` break time. No API
  break, no persistence migration. The tool/material contract is now locked
  by the versioned spec under `openspec/changes/tool-material-system/specs/items/spec.md`.

## [0.3.0] - 2026-04-27

### Added
- `RegionGenerator<V>` trait + `MultiGenerator<V>` + `MultiGeneratorPlugin<V>` —
  composite worlds dispatch chunks to regional generators in insertion order
  with a configurable fallback. A blanket impl for any `ChunkGenerator<V>`
  keeps existing single-generator setups working unchanged.
- Optional `tracing` Cargo feature wraps hot paths (greedy & neighbor meshing,
  world streaming, chunk unload, generator dispatch/poll, occlusion, capsule
  collision, raycast) in `tracing` spans. Zero overhead when disabled.
- Optional `tracy` Cargo feature routes those spans to a Tracy profiler client
  via `tracing-tracy`. Init helper `voxel_framework::profile::init_tracy()`
  for consumers to call before constructing the Bevy `App`.
- `docs/multiplayer-readiness.md` — audit and invariants for any future
  networking work; documents that the framework's simulation path is
  deterministic by construction (no `thread_rng`, no wall-clock reads).

### Changed
- **BREAKING**: `MobConfig::gravity` is now `Option<f32>` instead of `f32`.
  `Some(g)` keeps the previous grounded integration; `None` skips
  vertical-velocity application and `on_ground` snapping for zero-g games.
  `MobConfig::default()` returns `Some(20.0)`, so callers that build via
  `..MobConfig::default()` are unaffected. Explicit `gravity: 20.0` field
  literals must become `gravity: Some(20.0)`.
- `items`, `crafting`, and `mobs` modules are now gated behind same-named
  Cargo features. All three are in `default = ["items", "crafting", "mobs"]`,
  so existing consumers get them without configuration. Games that want only
  the engine layer can set `default-features = false`. Examples declare
  `required-features`: `basic_world` needs `items`; `minetest` needs all three.
- README adds a "Profiling" section documenting the new feature flags.

### Fixed
- Removed unused imports in `src/world/raycast.rs` test module surfaced by
  `cargo check --no-default-features`.

## [0.2.0] - 2026-04-22

### Added
- `VoxelCorePlugin` — pure engine plugin layer (world streaming, render, mesh,
  occlusion, mining, placement, loading) without game-specific systems
- `PauseMenuPlugin` — optional full pause menu with `PauseMenuState`
  (Playing / Paused / Settings), dark overlay, Resume/Settings/Quit buttons,
  FOV and SFX volume sliders, and `SfxRequest` integration
- `PauseMenuConfig` — configurable `Handle<Font>` for all pause menu text
- `PlayerPlugin<V>` — 6DOF zero-gravity jetpack player with capsule collision,
  mouse look, WASD movement, Q/E roll, and cursor management
- `UiPlugin` — `CrosshairPlugin`, `LoadingScreenPlugin`, `HotbarUiPlugin`,
  `PickupNotificationPlugin`
- `SkyboxPlugin` — procedural starfield and solid-color skybox modes
- `SfxPlugin` — two-layer audio architecture (event emitter + game-provided handler)
- `FragmentPlugin` — voxel fragment particles on block break
- `DropsPlugin` — item drop system with `DropTable` weighted random selection
- `HotbarPlugin` — hotbar selection state and scroll input
- Neighbor-aware greedy meshing (`generate_chunk_mesh_with_neighbors`) for
  seam-free chunk borders
- Save-on-unload: chunks written to disk when they stream out of view
- `OcclusionPlugin<V>` — hides chunks fully enclosed by solid neighbors
- `MiningPlugin` — pure-function voxel break API with break-time tracking,
  `VoxelBroken` events, and `MiningProgress` messages
- `PlacementPlugin` — pure-function voxel placement API with cooldown tracking
  and `VoxelPlaced` events
- `LoadingPlugin` — `LoadingProgress` messages and `WorldReady` event
- `PersistencePlugin<V>` — auto-save on `ChunkModified`, save-on-unload
- Dynamic LOD system (2 levels: full detail < 50 units, coarse > 50 units)
  with hysteresis to prevent mesh thrashing
- Sphere and capsule collision detection against solid voxels
- DDA raycast (`raycast`) returning `RaycastHit` with voxel coords and face normal
- Inventory system with `Inventory`, `InventorySlot`, `ItemCollector`, `MagnetConfig`
- Item persistence (`save_inventory` / `load_inventory`) in JSON format
- `WorldConfig` loaded from `world.toml` with TOML asteroid, lighting, and
  skybox configuration sections
- `VoxelPalette` resource for runtime voxel color lookups
- Comprehensive rustdoc coverage for all public modules, including conceptual
  guides, algorithm descriptions, ASCII diagrams, and code examples
- `CLAUDE.md` with architecture reference and development commands

### Changed
- `VoxelPlugin` now delegates to `VoxelCorePlugin` internally; existing code
  using `VoxelPlugin` is unaffected
- LOD simplified from 3 levels to 2 (removed intermediate step that caused
  visual artifacts near the first boundary)
- Default load distance reduced for better out-of-the-box performance
- Dependency build profiles optimized: Bevy and deps compile at opt-level 3
  in debug builds, own crate stays at opt-level 1

### Fixed
- `ClearColor` set to black in starfield skybox mode to prevent grey background
- Player capsule dimensions restored to correct proportions after erroneous resize
- Asteroid generator no longer applies Y-axis flattening to asteroid shapes
- `ItemPickedUp` message now correctly registered in `PickupNotificationPlugin`
- Empty chunks skipped during render to avoid redundant draw calls

## [0.1.0] - 2026-03-22

### Added
- Initial implementation: `VoxelPlugin`, `Chunk<V>`, `ChunkManager`,
  `ViewerPosition`, world streaming, greedy meshing, `AsteroidGenerator`,
  `GeneratorPlugin<V>`, `RenderPlugin<V>`, `MeshPlugin<V>`, FBM noise,
  binary chunk persistence, coordinate utilities
