# AGENTS.md — Building a game **with** voxel-framework

This file orients an AI agent (or a new contributor) who is **consuming**
`voxel-framework` to build a game. It is the fast mental model plus the
non-obvious runtime contracts. For the deep API, read the rustdoc
(`cargo doc --open`) and the [README](./README.md).

> Not building a game *with* the crate but working *on* the crate itself?
> See [`CONTRIBUTING.md`](./CONTRIBUTING.md) instead — that covers the repo's own
> workflow. It lives in the repository and is not part of the published crate.

---

## Stability & scope

`voxel-framework` 0.16 is the current package line intended for real Bevy
consumer crates, examples, and experiments. It targets Bevy 0.18 and Rust MSRV
1.89 (Bevy 0.18.1 requires 1.89.0). Treat it as useful but pre-1.0: public APIs
and the local persistence format may still change across 0.x minor releases.
Package metadata may be prepared before the corresponding crate and tag are published.

It is not a standalone game/editor, and it does not currently include
multiplayer/networking or long-term 1.0 save compatibility guarantees.

## What this is

`voxel-framework` is a **reusable Bevy 0.18 library**, not a game. There is no
`main.rs`. Your game is a separate crate that depends on it and **composes its
plugins**. It provides chunk storage, procedural generation, greedy meshing,
world streaming, PBR rendering, mining/placement, and an optional first-person
player (grounded by default, free flight opt-in).

Add it to your `Cargo.toml` (see the README Quick Start for git/tag forms) and:

```rust
use voxel_framework::prelude::*;
```

The prelude re-exports the game-facing API: plugins, the main resources,
components, messages and traits, and the functions a game calls itself.
Implementation helpers and low-level algorithms (noise, mesh generation,
chunk files, collision primitives) are imported from their module, for
example `voxel_framework::noise::fbm`.

## Core model (three abstractions)

- **`VoxelType`** (trait, `src/voxel.rs`) — every voxel palette implements it:
  is-solid, render color, and byte (de)serialization for persistence. The
  built-in **`DefaultVoxel`** enum (Air, Grass, Dirt, Stone, Sand, Wood, …, a
  neutral block world) works out of the box. The asteroid generator and its
  palette `AsteroidVoxel` are behind the optional `asteroid` feature.
- **`Chunk<V>`** (`src/chunk/`) — the storage unit: a **16×16×16** flat `Vec<V>`
  indexed `x*256 + y*16 + z`. Identified by a `ChunkCoord` (an `IVec3` where one
  unit = `CHUNK_SIZE` = 16 world units).
- **`ChunkGenerator<V>`** (trait, `src/generator/`) — async-safe procedural
  generator. Runs on a background `AsyncComputeTaskPool` thread and returns a
  fully populated `Chunk<V>`.

Everything is generic over `V: VoxelType`. Use `DefaultVoxel` unless you need a
custom palette.

## Compose the flat plugin catalog

The framework exposes a **flat catalog**, not a hierarchy of increasingly
game-like super-plugins. Pick explicit plugins by responsibility as your game
matures:

| Category | Responsibility | Examples |
|---|---|---|
| Engine | Streamable/renderable voxel-world foundation | `WorldPlugin`, `WorldConfigPlugin`, `RenderPlugin<V>`, `MeshPlugin<V>`, `OcclusionPlugin<V>`, `LoadingPlugin` |
| World Data | Chunk sources, generation, persistence, lifecycle data | `GeneratorPlugin<V>`, `MultiGeneratorPlugin<V>`, `PersistencePlugin<V>` |
| Gameplay | Reusable rules and author-defined horizontal data | `VoxelContentPlugin<V>`, `VoxelStatsPlugin`, `VoxelEffectsPlugin`, `MiningPlugin`, `PlacementPlugin`, `PlayerPlugin<V>` |
| Default Implementation | Replaceable presentation defaults | `UiPlugin`, `VoxelHudPlugin`, `SkyboxPlugin`, `FragmentPlugin`, `DefaultAudioPlugin`, `SettingsPlugin` |
| Convenience | Compatibility bundles and adapters | `VoxelCorePlugin<V>`, `VoxelPlugin<V>`, `MiningInputPlugin<V, I>`, `PlacementInputPlugin<V, I>` |

`VoxelCorePlugin<V>` and `VoxelPlugin<V>` remain useful starting points, but
they are convenience bundles rather than the primary architecture:

| Bundle | Gives you | Use when |
|---|---|---|
| `VoxelCorePlugin<V>` | Engine foundation plus mining and placement primitives | You want to own UI, audio, and other presentation choices |
| `VoxelPlugin<V>` | Core plus selected defaults: skybox, SFX events, hotbar with `items`, fragments, and UI with `ui` | You want a quick prototype or example |

Generation and persistence remain explicit World Data choices regardless of
the bundle:

- `GeneratorPlugin<V>` wires a generator into streaming and requires a
  `GeneratorResource<V>`. Without it, requested chunks are not procedurally
  generated.
- `PersistencePlugin<V>` optionally saves and loads modified chunks from disk.

### Core convenience bundle

```rust
App::new()
    .add_plugins(DefaultPlugins)
    .add_plugins(VoxelCorePlugin::<DefaultVoxel>::new())
    .add_plugins(GeneratorPlugin::<DefaultVoxel>::new())
    .insert_resource(GeneratorResource::<DefaultVoxel> {
        generator: std::sync::Arc::new(TerrainGenerator::new(TerrainConfig::default())),
    })
    .run();
```

### Quick-start bundle

```rust
App::new()
    .add_plugins(DefaultPlugins)
    .add_plugins(VoxelPlugin::<DefaultVoxel>::new())
    .add_plugins(GeneratorPlugin::<DefaultVoxel>::new())
    .add_plugins(PersistencePlugin::<DefaultVoxel>::new())
    .insert_resource(GeneratorResource::<DefaultVoxel> {
        generator: std::sync::Arc::new(TerrainGenerator::new(TerrainConfig::default())),
    })
    .run();
```

## Author-defined content, stats, and effects

These Gameplay plugins are independent horizontal building blocks:

- `VoxelContentPlugin<V>` initializes the block registry; with `items`,
  `ItemContentPlugin<I>` and `BlockDropContentPlugin<I>` initialize item and
  drop registries.
- `VoxelStatsPlugin` initializes an empty stat catalog and global value set;
  `StatSet` can also be attached to entities.
- `VoxelEffectsPlugin` initializes an empty effect catalog and active-effect
  set; `ActiveEffectSet` can also be attached to entities.

A stat registered in `StatRegistry` is present in every `StatSet` without
extra steps (inserted sets at once, existing sets before the next `Update`).
`StatChanged` lists the bounds a change reached and the thresholds it crossed
(`StatDefinition::threshold`): `reached_min()` fires once when a stat runs
out, so a game never compares values before and after itself.

The framework does **not** define health/oxygen/mana, poison/buffs, genre
categories, or other vertical presets. The game author registers definitions in
ordinary Rust setup systems and decides what ids, tags, and attributes mean.
Snapshots are deterministic and serializable for tooling, but there is no JSON
configuration schema competing with the Rust API.

## Author-defined retained HUD

`VoxelHudPlugin` is an explicit, non-generic Default Implementation plugin. It
initializes an empty `HudRegistry`, `HudValueSet`, and retained renderer; it is
not included in `UiPlugin`, `VoxelCorePlugin<V>`, or `VoxelPlugin<V>`. Register
neutral text, bar, icon, or bounded-segment definitions during `Startup`, then
publish screen-ready values from game-owned systems.

Put publishers in `HudSystemSet::Publish` when updates must render in the same
frame. Missing or mismatched values resolve safely to hidden state or a
compatible author fallback and emit transition-deduplicated `HudDiagnostic`
messages. To change an element's look with a value (a warning color below
a threshold, or while a flag the game publishes is true), add
`HudElementDefinition::style_when(HudStyleCondition, HudStyleOverride)`
rules instead of replacing the definition. Snapshot APIs are deterministic
inspection tools, not persistence or a JSON/config DSL.

The plugin can coexist with `UiPlugin` and custom Bevy UI. Migrate a custom
overlay element by element: preserve the game-owned query, publish its neutral
view value explicitly, verify the retained replacement, then remove the old UI
entity. Do not invent automatic stats/effects bridges, player discovery,
gameplay rules, or genre presets. See [`docs/hud.md`](./docs/hud.md) and
[`examples/hud.rs`](./examples/hud.rs). The HUD needs the `ui` feature (on by
default).

## Headless tests

`HeadlessPlugins` stands in for `DefaultPlugins` so a game's real
composition builds and updates in `cargo test` with no window, GPU or audio
device: task pools (generation runs), time, assets, states, keyboard and
mouse input, and empty `Mesh` / `Image` / `StandardMaterial` storage, plus
`Font` with the `ui` feature and `AudioSource` with `audio`. `HeadlessPlugins::without_generation()` stops
`GeneratorSystems` for tests that insert their own chunks. It does not move
saved data: insert `WorldStorage::new(temp_dir.path(), "test")`, or
`WorldStorage::disabled()` to write nothing. See the README "Headless Tests" section.

## Visor HUD mode

`HudMode` (a resource, default `Flat`) selects the HUD presentation.
`HudMode::Visor(VisorHudConfig { .. })` draws the hotbar, its label and the
left/right HUD panels in perspective (tilt, arc, side turn, eye distance,
gap, backdrop alpha); `VisorHudConfig::default()` looks exactly flat. It is
read every frame and is purely presentational: pointer hit-testing follows
the drawing, selection is unchanged. Tag a panel of your own with
`VisorHudZone` to turn it with a zone, and use
`app.register_visor_setting(param, SettingDef::stepper(..))` to let the
player change a parameter. Turned elements keep smooth edges and text, also
under `ImagePlugin::default_nearest()`. The hotbar sits 16 px above the
bottom edge; `HotbarPlacement::new(px)` raises it, in both modes. See the
README "Visor HUD Mode" section.

## Test automation

With the `automation` feature, `AutomationPlugin::enabled(config)` lets a
script or a remote client drive the game: press keys, mouse buttons and UI
buttons, turn the mouse wheel, move the camera, list the UI on screen, save
screenshots and exit with a status code.
It is inert unless the game adds it enabled, usually behind a command-line
flag of the game's own; the framework never turns it on by itself and a
release build without the feature contains none of it. Tag your UI with
`AutomationId` (always available) so scripts do not depend on visible text;
the built-in pause and settings menus, hotbar and loading screen already
carry stable ids (`pause.resume`, `settings.fov.increase`, …), listed in the
automation doc.

Automation scripts are JSON files. They are a test tool, not game
configuration, so they do not contradict the rule above that there is no JSON
schema competing with the Rust API. See [`docs/automation.md`](./docs/automation.md).

## Optional lighting

`SceneLightingPlugin`, `HeadlampPlugin` and `PlacedLightsPlugin` are explicit
Default Implementation plugins; no bundle adds them. `SceneLightingConfig`
describes a fixed sun, a shadowless fill light and the ambient light (all
`None` by default). `Headlamp` is a component the game puts on the entity that
carries the spot light; the framework never looks for a player or camera.
`PlacedLights` records point lights by voxel position and `PlacedLightBudget`
limits how many are spawned near the `ViewerPosition`. Records outlive their
chunk: the light entity is despawned while the chunk is unloaded and returns
when it loads. Records are not saved and are not removed when a voxel is
broken; the game does both. See the README "Lighting" section.

## Player inventory

With `items`, the player inventory is one `PlayerInventory<I>` component: the
9 hotbar slots (`HOTBAR_SLOTS`) and one equipment slot, with private fields.
Hotbar slot *i* is the slot `HotbarState::selected()` names as *i*. Pickup,
tool stats, placement, crafting and death drops read it; there is no
built-in storage, so extra slots are a `ContainerComponent<I>` of the game's
own. Another hotbar size only through `HotbarLayoutPlugin::new(n)` (in no
bundle) plus `PlayerInventory::with_layout(&layout)`. Save it with
`save_player_inventory` / `load_player_inventory`; the loader returns the
stacks that do not fit instead of dropping them. See `docs/hotbar.md`.

## Player death

With `PlayerPlugin`, every death is one respawn: full health, the player at
`PlayerSpawnPoint` and at rest, in the frame of the death and in
any `PlayerMode`. The game owns the cause: send `PlayerDamaged { amount }` to
hurt, or `PlayerDied` to kill outright, from a system ordered
`.before(PlayerRespawnSystems)` to have the death and the respawn in the same
frame (never order against the player's internal systems). Read
`PlayerRespawned { died_at, respawn_at }` to react; it is sent after the
player was moved.

The health is the stat `PlayerConfig::health_stat` (default `"health"`, 0 to
20 unless the game registers its own) in the `StatSet` of the player entity.
The framework ships no regeneration, poison or other effects: the game
changes the stat, and writes `PlayerModifiers` (speed, jump, gravity, mining
speed, damage taken) from its own effects.

The inventory is untouched unless the game adds `DeathDropsPlugin<I>`
(feature `items`, in no bundle), which leaves every stack of the
`PlayerInventory` (hotbar and equipment slot) at `died_at` as ordinary drops. A game makes ordinary
drops of its own with `spawn_dropped_item`. Every drop lasts 60 seconds
unless the game inserts `DropLifetime::new(secs)`, which then applies to all
of them alike, death drops included. See the README "Death and respawn" and
"Drops made by the game" sections.

## Styling the built-in UI

Each built-in screen is styled through resources the game inserts; all of
them default to the built-in look. Beyond the themes (`PauseMenuTheme`,
`LoadingScreenTheme`, `HudTheme`, and `UiFonts` for the two typefaces of
every built-in screen, the pause and settings menus included): `UiTextShadow` puts a shadow
behind the HUD, hotbar and notification text, and behind any text of the
game marked `ShadowedText`; `PauseMenuButtonOutlines` draws menu buttons with
a border; `LoadingScreenLayout` adds a permanent heading, words the progress
line (`{loaded}`, `{total}`, `{percent}`) and sizes the bar. See the README
sections "Text Shadow", "Outlined buttons" and "Loading Screen".

## Where a world is stored

`WorldStorage` is the one place a game chooses where its world is stored:
`{root}/{world}/` (default `worlds/world/`, relative to the working
directory) holds the saved chunks, `player_data.json`, `settings.json` and
`world.json`. Insert it once while building the app, for example
`insert_resource(WorldStorage::new(data_dir, "survival"))`; the plugins that
use it (`PersistencePlugin`, `PlayerPlugin`, `SettingsPlugin`,
`WorldManifestPlugin`) only add the default when none is present.
`WorldStorage::disabled()` reads and writes no world file, for tests and
tools: chunks are generated and never saved, the player spawns at
`PlayerConfig::spawn_position`. See the README "Where a world is stored".

## Optional saved settings

`SettingsPlugin` is an explicit Default Implementation
plugin; no bundle adds it. It applies the world's `settings.json` (field of
view, SFX volume, render distance, mouse sensitivity) to the configuration
resources at startup, before the player spawns, and writes the file when a
`SaveSettingsRequest` (module `settings`) arrives, which the pause menu
sends when the player leaves its settings screen. See the README "Saving the settings" section.

A game adds its own options to that screen with
`app.register_setting(SettingDef::toggle(..))` or `SettingDef::stepper(..)`.
The framework shows, stores and saves them (`CustomSettings`, under `custom`
in the same file) and never interprets them: react to `SettingChanged { key }`
in your own system.

## Pause and time of day

Every gameplay system reads one pause state, `PauseState` (`Playing` /
`Paused`, module `pause`), registered by `PausePlugin`. `PauseMenuPlugin`
adds it and sets it from Escape and its buttons; its screens are the
sub-state `PauseMenuState { Main, Settings }`. A game with its own pause or
inventory screen adds `PausePlugin` and sets `NextState<PauseState>`: the
player, the input adapters (`GameplayInputSystems`) and the crosshair stop
with it. Gate your own gameplay on `in_state(PauseState::Playing)`.

The time of day is `WorldClock` (module `world`), advanced by
`WorldClockPlugin`. Mob spawn windows read it; `DayCyclePlugin` (module
`lighting`) adds the clock and lights the scene from it.

## Runtime contracts & gotchas (the things that bite)

These are not obvious from the type signatures — get them wrong and it silently
does nothing:

1. **`ViewerPosition` must be updated every frame.** Streaming loads/unloads
   chunks around it. It starts at the world origin: if your game never writes
   it, only the chunks around the origin load and streaming never follows the
   camera. Keep it in sync with your camera in an `Update` system.
   `PlayerPlugin` does it for its own player (`player_sync_viewer`), from the
   spawn on.
2. **Generators run on background threads — never touch the Bevy `World`.**
   `ChunkGenerator::generate` runs off the main thread. Everything it needs must
   be owned/`Send + Sync` (that's why generators are wrapped in `Arc`). No
   `Commands`, no `Res`, no `Query` inside a generator.
3. **Mining & Placement are pure functions you call yourself.** `tick_mining`,
   `stop_mining`, `try_place_voxel`, `tick_placement` are plain functions invoked
   from *your* systems. The plugins only initialize resources/messages — they do
   not run the interaction loop for you.
4. **HUD values are author-published view data.** The framework never discovers
   players or mirrors stats/effects automatically. Use `HudSystemSet::Publish`
   for same-frame retained updates.
5. **`world.toml` is read from the current working directory at startup.** Missing
   file → defaults. `WorldConfig::from_file(path)` loads an explicit one.
6. **Mining, placement and the crosshair target need an `InteractionCamera`.**
   They raycast from the one entity with that marker and ignore every other
   camera. `PlayerPlugin` puts it on its camera; a game that spawns its own
   camera must add it, or those systems do nothing (one logged warning).
   Keys and buttons are `InputAction`s rebound through `InputBindings`, never
   fixed `KeyCode`s.
7. **Chunks are 16³.** Index math is `x*256 + y*16 + z`. Coordinates are in chunk
   units (1 unit = 16 world units) via `ChunkCoord`.

## Cargo features

| Feature | Default | Purpose |
|---------|---------|---------|
| `items` | yes | Inventory, hotbar, drops (their UI also needs `ui`) |
| `crafting` | yes (implies `items`) | Recipe registry, crafting |
| `mobs` | yes | Hostile/passive mob AI |
| `audio` | yes | Sound playback through Bevy audio (`DefaultAudioPlugin`); the sound requests exist without it |
| `ui` | yes | The `ui` module (built-in screens, hotbar, HUD, visor, fonts) and `CraftingUiPlugin` |
| `tracing` | no | Internal profiling spans on hot paths |
| `tracy` | no (implies `tracing`) | Route spans to a Tracy client |
| `automation` | no (implies `ui`) | Scripted steps, screenshots and a localhost-only remote endpoint for tests |
| `asteroid` | no | The asteroid generator, its palette `AsteroidVoxel` and `AsteroidConfigToml` |

## Commands

| Command | Environment | Purpose |
|---|---|---|
| `cargo check` | Headless | Verify compilation; use this, never `cargo build` |
| `cargo test` | Headless | Run pure-logic and selected runtime tests |
| `cargo run --example content_definitions` | Headless; requires `items` (enabled by default) | Inspect author-defined blocks, items, and drops |
| `cargo run --example stats_definitions` | Headless | Inspect author-defined global/entity stats |
| `cargo run --example effect_definitions` | Headless | Inspect author-defined global/entity effects |
| `cargo run --example hud` | Headless; requires `ui` (enabled by default) | Inspect neutral retained HUD definitions, same-frame publication, and updates |
| `cargo run --example terrain_materials` | Graphical; display required; feature-independent | See one voxel type drawn with a game-registered material |
| `cargo run --example ui_styling` | Graphical; display required; requires `ui` (enabled by default) | See the loading screen layout and the HUD text shadow over bright terrain |
| `cargo run --example visual_check --features asteroid -- --static-sky` | Graphical; display required; requires `items`, `ui` (enabled by default) and `asteroid` | Turn on one optional presentation feature per flag (particles, static sky, lighting, crosshair styles, mining overlay, hotbar style, fonts, camera response) |
| `cargo run --example basic_world --features asteroid` | Graphical; display required; requires `items`, `crafting`, `ui` (enabled by default) and `asteroid` | Run the small playable asteroid example |
| `cargo run --example survival_terrain` | Graphical; display required; requires `items`, `crafting`, `mobs`, `ui` and `audio` (enabled by default) | Run the larger integration example |

## Where to look next

- **[CONTRACT.md](./CONTRACT.md)** — what every game on the framework has in
  common, what a game may change, what the framework never does, and which
  rules the code does not follow yet.
- **[README.md](./README.md)** — full guide: world config, persistence, LOD,
  occlusion, mining/placement, player, custom voxel types, custom generators.
- **[examples/basic_world.rs](./examples/basic_world.rs)** — minimal working game
  (asteroid world, texture array, player). Walkthrough in
  [examples/basic_world.md](./examples/basic_world.md).
- **[examples/survival_terrain.rs](./examples/survival_terrain.rs)** — advanced example
  (`items,crafting,mobs`).
- **[examples/content_definitions.rs](./examples/content_definitions.rs)**,
  **[examples/stats_definitions.rs](./examples/stats_definitions.rs)**, and
  **[examples/effect_definitions.rs](./examples/effect_definitions.rs)** —
  headless examples of the author-defined horizontal APIs.
- **[docs/automation.md](./docs/automation.md)** — scripted steps, screenshots
  and remote control for automated checks.
- **[docs/hud.md](./docs/hud.md)** and
  **[examples/hud.rs](./examples/hud.rs)** — retained HUD publication,
  scheduling, migration, fallbacks, inspection, and a neutral headless example.
- **`src/prelude.rs`** — the list of names the prelude re-exports.
- **`src/lib.rs`** — crate-level rustdoc with the plugin architecture overview.
