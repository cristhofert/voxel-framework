# voxel-framework

> A reusable voxel engine framework built on [Bevy](https://bevyengine.org/).

## Features

- 16×16×16 voxel chunks with efficient flat-array storage
- Greedy meshing with LOD support and neighbor-aware face culling
- Seam-free borders via neighbor-aware meshing (default in the live system)
- Pluggable `ChunkGenerator` trait — bring your own world generation
- Built-in `TerrainGenerator` (heightmap terrain) and, behind the `asteroid` feature, an `AsteroidGenerator` with FBM noise and mineral distribution
- World streaming — automatic chunk load/unload based on viewer position
- Save-on-unload — edited chunks written to disk when streaming out
- PBR rendering via Bevy's `StandardMaterial` with vertex colors
- Binary chunk persistence
- Dynamic LOD (2 levels based on viewer distance)
- Auto-save chunk persistence (optional, disk-backed)
- TOML world configuration via `world.toml`
- Coordinate utilities for world/chunk/voxel space conversions
- Occlusion culling — chunks surrounded by solid neighbors are auto-hidden
- Capsule-voxel collision for player movement
- Mining API — break-time tracking and `VoxelBroken` events
- Block placement API — cooldown tracking and `VoxelPlaced` events
- Loading progress — `LoadingProgress` messages and a `WorldReady` event for loading screens

## Release Status & Stability

`voxel-framework` 0.16 is the current package line for this Bevy-first voxel game
framework. It is intended to be usable by real consumer crates, examples, and
experiments, but it is not a 1.0 stability promise yet. Package metadata and
guidance may be prepared before the corresponding crate and tag are published.

Version **0.9.0** introduces focused player input and explicit click-to-capture.
Players start with a free cursor; losing focus releases control. See the player
section and CHANGELOG migration notes for changes to public system signatures.

Compatibility target:

| Area | Current status |
|---|---|
| Crate version | `0.16.x` |
| Bevy version | `0.18` |
| Rust version | MSRV `1.89` |
| Stability | Public API can still change across `0.x` minor releases |
| Distribution | crates.io for released versions; git tags for pinned source installs |

Bevy 0.18.1 and `bevy_ecs` require Rust 1.89.0. The MSRV CI lane uses
Rust 1.89.0 for `cargo check --locked --lib` with default, no-default, and
all features, plus focused inventory, crafting, and persistence tests on Linux.
Since this library does not track `Cargo.lock`,
CI resolves a fresh lockfile on that toolchain before the locked checks;
consumer dependency resolutions and other targets may require newer Rust.

The candidate gate covers formatting, feature combinations, doctests, integration
tests, exact Rust 1.89.0 checks, documentation, package contents, and targeted
Windows inventory-persistence tests. The CI workflow in `.github/workflows/rust.yml`
supports these gates without using `cargo build`. Candidate preparation does not
publish, push, tag, or integrate the candidate; publication is a separate human
decision after validation.

## Inventory-backed hotbar

With `items`, the hotbar has `HOTBAR_SLOTS` (9) slots and the player inventory
is a `PlayerInventory<I>`: those 9 slots and one equipment slot, with private
fields. There is no built-in storage; extra slots are a `ContainerComponent<I>`
of the game's own. Another hotbar size comes only from the opt-in
`HotbarLayoutPlugin::new(n)`, with `PlayerInventory::with_layout(&layout)`.

```rust
fn spawn_inventory(mut commands: Commands) {
    commands.spawn(PlayerInventory::<DefaultItem>::new());
}
```

Add `HotbarContentPlugin<I>` alongside `HotbarUiPlugin` to display the player
inventory's icons, quantities, and selected item name.
Register explicit associations with `ItemIconPalette<I>::register_voxel` to
reuse material colors without images or matching item/voxel IDs.
The existing slot-only UI remains available. See [the hotbar guide](docs/hotbar.md)
and `cargo run --example hotbar_icons -- 800 600 --verify`.
These APIs are available starting with version 0.10.4.

Slot borders are styled with the `HotbarSlotStyle` resource: border width and
color for normal and selected slots, plus `empty_slot_alpha` to fade empty
slots when `HotbarContentPlugin<I>` is present. Its defaults reproduce the
previous hardcoded look. Insert `HotbarPickupPulse { scale, duration }` to make
the slot that received a picked-up item pulse briefly; it is disabled by
default and every value comes from the game.

```rust
app.insert_resource(HotbarSlotStyle {
    border_width: 1.0,
    selected_border_width: 3.0,
    empty_slot_alpha: 0.2,
    ..Default::default()
})
.insert_resource(HotbarPickupPulse { scale: 1.15, duration: 0.2 });
```

The hotbar sits 16 logical pixels above the bottom edge of the window. Insert
`HotbarPlacement::new(px)` to move it up: `px` is the distance from the
bottom edge to the bottom of the slot row, and the held-item label moves with
it. It is read every frame and applies in both HUD modes.

```rust
app.insert_resource(HotbarPlacement::new(96.0));
```

## Visible collectible drops

With the `items` feature, explicitly compose `DropsPlugin<V, I>` for gameplay and
`DropVisualPlugin<I>` for optional default presentation. The latter draws small,
unlit cubes using item colors and shared assets; it requires no external art or
lights. Full inventories retain drops, partial pickups retain their remainder,
and lifetime expiration works without a collector. Insert a `DropVisualConfig`
to make waiting drops spin and bob; the motion is applied to a child entity, so
a drop's own position is never changed. The game owns the camera,
mining input, mappings, and collector/container entities.

See [the drop integration guide](docs/drops.md) and run
`cargo run --example drops --no-default-features --features items,ui` for a visible
collection/expiration demo. These plugins are not added by convenience bundles.

## Known Limitations

- This is a framework/library, not a complete editor or standalone game. Your
  game crate still owns window setup, input choices, game state, and custom UX.
- `basic_world`, `survival_terrain` and the other graphical examples require a working
  display. `content_definitions`, `stats_definitions`, `effect_definitions` and
  `hud` use `MinimalPlugins` and run headlessly in a terminal.
  Headless examples and tests do not replace manual playtesting of the
  graphical runtime.
- `ViewerPosition` must be kept in sync with your camera/player every frame; it
  drives chunk streaming. If it never changes, no new chunks stream in.
- `ChunkGenerator::generate` runs on background threads. Generators must be
  deterministic, owned, and `Send + Sync`; they must not access the Bevy
  `World`, `Commands`, `Res`, or `Query`.
- Mining and placement expose reusable state machines and helper functions. You
  still decide when to call them from your own input systems unless you opt into
  the provided input-adapter plugins.
- Persistence is disk-backed chunk persistence for local worlds. The binary
  format is suitable for `0.x` projects but should not be treated as a permanent
  1.0 save-file compatibility guarantee yet.
- Multiplayer, networking, world editing tools, and advanced asset pipelines are
  outside the current release scope.


## Plugin Architecture

`voxel-framework` is a flat catalog of composable Bevy plugins grouped by
responsibility. Games choose the plugins they need from these official
categories:

| Category | Meaning | Examples |
|---|---|---|
| Engine | Foundation for streamable/renderable voxel worlds | `WorldPlugin`, `RenderPlugin<V>`, `MeshPlugin<V>`, `OcclusionPlugin<V>`, `LoadingPlugin` |
| World Data | Chunk sources, generation, persistence, lifecycle data | `GeneratorPlugin<V>`, `MultiGeneratorPlugin<V>`, `PersistencePlugin<V>` |
| Gameplay | Reusable rules and interactions | `VoxelContentPlugin<V>`, `VoxelStatsPlugin`, `VoxelEffectsPlugin`, `MiningPlugin`, `PlacementPlugin`, `PlayerPlugin<V>`, `HotbarPlugin`, `DropsPlugin<V, I>` |
| Default Implementation | Replaceable UI/audio/visual defaults | `UiPlugin`, `VoxelHudPlugin`, `SkyboxPlugin`, `FragmentPlugin`, `DropVisualPlugin<I>`, `DefaultAudioPlugin` |
| Convenience | Bundles, input adapters, compatibility, recipes/prototyping helpers | `VoxelCorePlugin<V>`, `VoxelPlugin<V>`, `MiningInputPlugin<V, I>`, `PlacementInputPlugin<V, I>` |

The categories are also exposed as marker traits:
`EnginePlugin`, `WorldDataPlugin`, `GameplayPlugin`,
`DefaultImplementationPlugin`, and `ConveniencePlugin`.

`VoxelCorePlugin<V>` and `VoxelPlugin<V>` are convenience bundles kept for
compatibility and quick starts. They are useful, but they are not the primary
architecture:

| Bundle | What it composes |
|---|---|
| `VoxelCorePlugin<V>` | Engine foundation plus the lightweight gameplay primitives `MiningPlugin` and `PlacementPlugin` |
| `VoxelPlugin<V>` | `VoxelCorePlugin<V>` plus selected defaults: fragments, skybox, SFX events, UI when the `ui` feature is enabled, and hotbar when the `items` feature is enabled |

`GeneratorPlugin<V>` and `PersistencePlugin<V>` are explicit World Data choices
regardless of which convenience bundle you use.

`VoxelContentPlugin<V>`, `VoxelStatsPlugin`, and `VoxelEffectsPlugin` are
independent, horizontal Gameplay choices. They initialize empty registries and
runtime state for definitions owned by the game author; they do not install a
vertical genre preset or a JSON-driven configuration layer. Register only the
content, stats, and effects your game needs through the Rust API. Deterministic
snapshots are available for tooling and may be serialized by the caller, but
they are not a second configuration model.

```rust
// Compatibility bundle: historical core runtime
App::new()
    .add_plugins(DefaultPlugins)
    .add_plugins(VoxelCorePlugin::<DefaultVoxel>::new())
    .add_plugins(GeneratorPlugin::<DefaultVoxel>::new());

// Quick-start bundle for examples/prototypes
App::new()
    .add_plugins(DefaultPlugins)
    .add_plugins(VoxelPlugin::<DefaultVoxel>::new())
    .add_plugins(GeneratorPlugin::<DefaultVoxel>::new());
```

## Quick Start

Add the dependency to your `Cargo.toml`. Use crates.io for released versions;
for unreleased candidate development, use a local checkout or an explicitly
chosen repository revision. Do not assume candidate metadata implies a tag.

```toml
[dependencies]
# Option A — released 0.16 line (recommended for consumers):
voxel-framework = "0.16"

# Option B — local clone side-by-side (development):
voxel-framework = { path = "../voxel-framework" }

# Option C — from the matching release tag:
voxel-framework = { git = "https://github.com/cristhofert/voxel-framework", tag = "v0.16.2" }

# Option D — follow the dev branch (bleeding-edge):
voxel-framework = { git = "https://github.com/cristhofert/voxel-framework", branch = "dev" }

bevy = "0.18"
```

> To run the bundled examples, clone the repository — the demo `assets/` live in the repo and are not pulled in automatically when depending via git.

### Cargo features

| Feature | Default | What it adds |
|---|---|---|
| `items` | yes | Inventory, hotbar, drops |
| `crafting` | yes (implies `items`) | Recipe registry and crafting |
| `mobs` | yes | Mob registry, AI and spawner |
| `audio` | yes | Sound playback with Bevy audio (`DefaultAudioPlugin`, Ogg Vorbis). The sound requests (`SfxPlugin`, `SfxRequest`, `SfxConfig`) exist without it |
| `ui` | yes | The built-in screens and HUD (the `ui` module: crosshair, loading screen, hotbar, pickup notifications, pause and settings menus, retained HUD, visor) and `CraftingUiPlugin` |
| `asteroid` | no | The asteroid generator and its palette |
| `automation` | no (implies `ui`) | Scripted steps, screenshots and a remote endpoint for tests |
| `tracing`, `tracy` | no | Profiling spans |

A dedicated server, a headless tool or a game with its own UI and sound can
turn `audio` and `ui` off and skip Bevy's audio stack (including ALSA on
Linux) and its UI and text stack:

```toml
voxel-framework = { version = "0.16", default-features = false, features = ["items", "crafting", "mobs"] }
```

`VoxelPlugin` then adds no built-in UI, and `HeadlessPlugins` registers no
`Font` or `AudioSource` storage.

### Choosing the right starting point

| I want to... | Start with | Notes |
|---|---|---|
| See a working voxel world fast | `cargo run --example basic_world --features asteroid` | Best first smoke test after cloning the repo |
| Build a prototype with defaults | `VoxelPlugin<V>` + `GeneratorPlugin<V>` | Includes core runtime, UI/visual helpers, and SFX request generation; audio playback remains opt-in |
| Build my own game UI/audio | `VoxelCorePlugin<V>` + `GeneratorPlugin<V>` | Keeps rendering, streaming, meshing, mining and placement primitives |
| Add procedural generation | `GeneratorPlugin<V>` + `GeneratorResource<V>` | Your generator implements `ChunkGenerator<V>` |
| Save modified chunks | `PersistencePlugin<V>` | Writes under `worlds/world/chunks`; choose the world with `WorldStorage` |
| Drive loading screens | `LoadingPlugin` / `WorldReady` / `LoadingProgress` | Bundled by the convenience plugins |
| Mine or place blocks manually | `MiningPlugin` / `PlacementPlugin` | Call `tick_mining`, `stop_mining`, `try_place_voxel`, and `tick_placement` from your systems |
| Publish an author-defined retained HUD | `VoxelHudPlugin` | Explicit, non-generic, domain-neutral, and not included in `UiPlugin` or convenience bundles |
| Use included item/hotbar UX | default features or `--features items,ui` | Enables inventory, hotbar, drops, and related UI |

Minimal `main.rs` that spawns a terrain world with config and persistence:

```rust
use std::sync::Arc;
use bevy::prelude::*;
use voxel_framework::prelude::*;

fn main() {
    App::new()
        .add_plugins(DefaultPlugins)
        // Registers WorldPlugin, RenderPlugin, MeshPlugin, and WorldConfigPlugin.
        .add_plugins(VoxelPlugin::<DefaultVoxel>::new())
        // Registers the async generation system.
        .add_plugins(GeneratorPlugin::<DefaultVoxel>::new())
        // Enables auto-save on chunk modification under worlds/world/chunks.
        .add_plugins(PersistencePlugin::<DefaultVoxel>::new())
        // Supply the generator implementation.
        .insert_resource(GeneratorResource::<DefaultVoxel> {
            generator: Arc::new(TerrainGenerator::new(TerrainConfig::default())),
        })
        .add_systems(Startup, setup)
        .run();
}

fn setup(mut commands: Commands, mut viewer: ResMut<ViewerPosition>) {
    // Drive chunk streaming by keeping ViewerPosition in sync with the camera.
    viewer.position = Vec3::new(0.0, 50.0, 100.0);

    commands.spawn((
        Camera3d::default(),
        Transform::from_xyz(0.0, 50.0, 100.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));

    commands.spawn((
        DirectionalLight { illuminance: 10_000.0, shadows_enabled: true, ..default() },
        Transform::from_xyz(100.0, 200.0, 100.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
}
```

Update `ViewerPosition` every frame so the streaming system knows where to load chunks:

```rust
fn sync_viewer(
    mut viewer: ResMut<ViewerPosition>,
    camera: Query<&Transform, With<Camera3d>>,
) {
    if let Ok(t) = camera.single() {
        viewer.position = t.translation;
    }
}
```

Run the bundled example:

```sh
cargo run --example basic_world --features asteroid
```

### Bundled examples

| Example | Runtime | Purpose |
|---|---|---|
| `content_definitions` | Headless (`MinimalPlugins`); requires `items` (enabled by default) | Author-defined blocks, items, drops, validation, and snapshots |
| `stats_definitions` | Headless (`MinimalPlugins`) | Author-defined global/entity stats, mutation helpers, and messages |
| `effect_definitions` | Headless (`MinimalPlugins`) | Author-defined global/entity effects, ticking, and lifecycle messages |
| `hud` | Headless (`MinimalPlugins`); requires `ui` (enabled by default) | Neutral text, bar, icon, and segment definitions with same-frame publication and retained updates |
| `terrain_materials` | Graphical; display required; feature-independent | A custom palette where one voxel type is drawn with a game-registered material |
| `ui_styling` | Graphical; display required; requires `ui` (enabled by default) | The loading screen layout and the text shadow of a retained HUD element over bright terrain |
| `visual_check` | Graphical; display required; requires `items`, `ui` and `asteroid` | One flag per optional presentation feature of the 0.13 line, for automated visual checks |
| `basic_world` | Graphical; display required; requires `items`, `crafting`, `ui` (enabled by default) and `asteroid` | Small playable asteroid world; see [`examples/basic_world.md`](examples/basic_world.md) |
| `survival_terrain` | Graphical; display required; requires `items`, `crafting`, `mobs`, `ui` and `audio` (enabled by default) | Larger integration example, including day/night mob spawn rules |
| `drops` | Graphical; display required; requires `items` and `ui` | Visible drops, collection and expiry; see [the drop guide](docs/drops.md) |
| `hotbar_icons` | Graphical; display required; requires `items` and `ui` | Inventory-backed hotbar icons and layout checks; see [the hotbar guide](docs/hotbar.md) |
| `player_focus` | Graphical; display required | Diagnostic for click-to-capture, Escape and focus loss |

The headless examples are the fastest way to inspect author-defined APIs without
opening a window. The HUD, stats, and effects examples do not require optional
framework features.

## Module Overview

| Module | Description |
|---|---|
| `voxel` | `VoxelType` trait, the neutral `DefaultVoxel` palette, and `VoxelPalette` resource |
| `content` | Author-defined `BlockDefinition`, `BlockRegistry`, and `VoxelContentPlugin` |
| `stats` | Author-defined `StatDefinition`, `StatRegistry`, `StatSet`, and `VoxelStatsPlugin` |
| `effects` | Author-defined `EffectDefinition`, `EffectRegistry`, `ActiveEffectSet`, and `VoxelEffectsPlugin` |
| `ui::hud` | Author-defined `HudRegistry`, `HudValueSet`, retained presentations, and explicit `VoxelHudPlugin` |
| `chunk` | `Chunk<V>` flat-array storage, `ChunkCoord`, constants, coordinate utilities, and binary persistence |
| `noise` | Seed-based value noise, FBM, and `hash3` — no external noise crates |
| `particles` | `AmbientParticlesPlugin`: sparse unlit particles kept around the viewer |
| `generator` | `ChunkGenerator<V>` trait, `GeneratorPlugin`, and `GeneratorResource` |
| `generator::asteroid` | Feature `asteroid`: `AsteroidGenerator` with FBM surface deformation and mineral veins, its palette `AsteroidVoxel` and `AsteroidConfigToml` |
| `mesh` | Greedy meshing (`generate_chunk_mesh`, `generate_chunk_mesh_with_neighbors`), `MeshPlugin`, LOD computation |
| `world` | `ChunkManager`, `ViewerPosition`, lifecycle events, streaming system, `WorldPlugin`, `WorldConfig`, `PersistencePlugin` |
| `world/occlusion` | `OcclusionPlugin`, `is_chunk_occluded` — hides chunks fully enclosed by solid neighbors |
| `world/collision` | Sphere and capsule collision detection and resolution against solid voxels |
| `world/clock` | `WorldClock` (time of day) and `WorldClockPlugin`, read by mob spawn windows and the day cycle |
| `interaction/mining` | `MiningPlugin`, `AreaMiningPlugin`, `AreaMiningConfig`, `MiningConfig`, `MiningState`, `tick_mining`, `stop_mining`, `VoxelBroken`, `MiningProgress` |
| `interaction/mining_overlay` | Optional `MiningOverlayPlugin`, `MiningOverlayConfig`, `MiningOverlayStage`, `mining_overlay_stage` |
| `interaction/placement` | `PlacementPlugin`, `PlacementConfig`, `PlacementState`, `try_place_voxel`, `tick_placement`, `VoxelPlaced` |
| `pause` | `PauseState` (`Playing` / `Paused`) and `PausePlugin`: the pause every gameplay system reads |
| `world/loading` | `LoadingPlugin`, `LoadingProgress`, `WorldReady`, `WorldLoadingState` |
| `render` | `RenderPlugin`: a shared `StandardMaterial` for vertex-colored chunks, or the texture-array `ChunkMaterial` when `ChunkTextureArray` is inserted; `TerrainMaterials` for per-voxel materials |
| `player` | First-person player, grounded by default with opt-in free flight (`PlayerPlugin`, `PlayerConfig`, capsule collision) |
| `lighting` | Optional `DayCyclePlugin` (sun following `WorldClock`), `SceneLightingPlugin` (fixed sun, fill light, ambient), `HeadlampPlugin` and `PlacedLightsPlugin` |
| `ui/pause_menu` | Optional `PauseMenuPlugin` with the screen sub-state `PauseMenuState`, `PauseMenuConfig` and `PauseMenuTheme` |
| `settings` | `PersistedSettings`, `SaveSettingsRequest` and the optional `SettingsPlugin`, which loads and saves the pause menu settings of a world |
| `audio` | `SfxPlugin` request layer (`SfxRequest`, `PitchedSfxRequest`, `SfxConfig`), `DefaultAudioPlugin` playback, `SfxFilter` |
| `prelude` | Convenience re-export of the game-facing API: plugins, main resources, components, messages, traits and the functions a game calls; helpers stay at their module path |

## Author-defined Content

`VoxelContentPlugin<V>` initializes a `BlockRegistry<V>` resource.
With the `items` feature enabled, `ItemContentPlugin<I>` and
`BlockDropContentPlugin<I>` also provide `ItemRegistry<I>` and
`BlockDropRegistry<I>`. These registries do **not** create a game, ship
space/survival presets, or impose a closed list of gameplay categories. They are
horizontal tools: the game author registers content definitions and decides what
their gameplay attributes mean.

For setup code that should fail loudly, registries also expose `require(...)`
helpers and block-drop validation:

- `BlockRegistry::require("id")` / `ItemRegistry::require("id")` return explicit
  missing-id errors instead of `Option`.
- `BlockDropRegistry::validate_blocks(&blocks)` catches drops attached to block
  ids that were never registered.
- `BlockDropRegistry::validate_items(&items)` catches drops that produce item
  values that were never registered.
- `DropsPlugin<V, I>` reads `BlockDropRegistry` directly: when a voxel breaks
  it rolls the drops of its block (`BlockDropRegistry::drops_for_voxel`). A
  voxel without a block definition, or a block without drops, drops nothing.
  `replace_drops(id, drops)` overrides the drops of one block.
- `snapshot()` on block, item, and drop registries returns deterministic
  serializable data for docs, tooling, manifests, or AI inspection.

The framework only separates two concerns:

1. **Engine contracts** — technical facts the voxel runtime may need, such as
   whether a block emits mesh geometry, collides, has opacity, color, or texture
   layers.
2. **Author-defined gameplay data** — arbitrary attributes and tags such as
   hardness, rarity, mana conductivity, drops, faction, temperature, item mass,
   or tool rules.

```rust
use bevy::prelude::*;
use voxel_framework::prelude::*;

fn register_blocks(mut blocks: ResMut<BlockRegistry<DefaultVoxel>>) {
    blocks
        .register(
            BlockDefinition::new("moon_regolith", DefaultVoxel::Sand)
                .named("Moon Regolith")
                .tag("terrain")
                .attribute("hardness", 0.8)
                .attribute("dusty", true)
                .attribute("drops", ContentValue::strings(["moon_regolith"])),
        )
        .expect("block id and voxel value should be unique");
}

App::new()
    .add_plugins(MinimalPlugins)
    .add_plugins(VoxelContentPlugin::<DefaultVoxel>::new())
    .add_systems(Startup, register_blocks);
```

With the `items` feature, item and drop content uses the same author-defined
style:

```rust
use bevy::prelude::*;
use voxel_framework::prelude::*;

fn register_items_and_drops(
    mut items: ResMut<ItemRegistry<DefaultItem>>,
    mut drops: ResMut<BlockDropRegistry<DefaultItem>>,
) {
    items
        .register(
            ItemDefinition::new("moon_regolith", DefaultItem::Sand)
                .named("Moon Regolith")
                .tag("building_material")
                .attribute("mass", 0.4),
        )
        .expect("item id and item value should be unique");

    drops.register_drop(
        "moon_regolith",
        BlockDropDefinition::new(DefaultItem::Sand, DropCount::range(1, 3)),
    );

    drops.validate_items(&items).expect("drops should use registered items");
}

App::new()
    .add_plugins(MinimalPlugins)
    .add_plugins(VoxelContentPlugin::<DefaultVoxel>::new())
    .add_plugins(ItemContentPlugin::<DefaultItem>::new())
    .add_plugins(BlockDropContentPlugin::<DefaultItem>::new())
    // Breaking a voxel spawns the drops of its block.
    .add_plugins(DropsPlugin::<DefaultVoxel, DefaultItem>::new())
    .add_systems(Startup, register_items_and_drops);
```

The terrain palette ships the drops it had before 0.15 (each block with an
item of the same kind drops one of it) as `DefaultItem::terrain_block_drops()`,
for the block ids of `DefaultVoxel::block_definitions()`; no plugin
registers them:

```rust
use bevy::prelude::*;
use voxel_framework::prelude::*;

fn register_terrain(
    mut blocks: ResMut<BlockRegistry<DefaultVoxel>>,
    mut drops: ResMut<BlockDropRegistry<DefaultItem>>,
) {
    for definition in DefaultVoxel::block_definitions() {
        blocks.insert_or_replace(definition);
    }
    for (block_id, drop) in DefaultItem::terrain_block_drops() {
        drops.register_drop(block_id, drop);
    }
    // Stone drops cobblestone instead of nothing.
    drops.replace_drops("stone", [BlockDropDefinition::fixed(DefaultItem::Cobblestone, 1)]);
}
```

Run the headless content example:

```sh
cargo run --example content_definitions
```

The example also prints a JSON block-content snapshot so you can see the exact
author-defined content surface exposed to external tools.

## Author-defined Stats

`VoxelStatsPlugin` initializes two empty resources:

- `StatRegistry` — the catalog of stats the game author chooses to define.
- `StatSet` — runtime values keyed by those author-defined stat ids.

The plugin intentionally registers **no** default health, stamina, oxygen, mana,
hunger, thirst, or body schema. Those are game decisions. A survival game can
define `oxygen`; an RPG can define `mana`; an arcade sandbox can define no stats
at all. The framework only provides ids, bounds, clamping, mutation helpers,
metadata, tags, and deterministic snapshots.

For inspection, `StatSet::normalized(id, &registry)` returns a `0.0..=1.0`
ratio across the stat bounds, while `is_at_or_below`,
`is_at_or_above`, `is_at_or_below_percent`, and
`is_at_or_above_percent` give authors small threshold helpers. These helpers are
for the author's own UI, rules, effects, alarms, or progression systems; the
framework still does **not** implement any of those layers or assign gameplay
meaning to a stat id.

`StatSet` works in two scopes:

- **Global stats**: use the `StatSet` resource initialized by
  `VoxelStatsPlugin` for world/session values.
- **Entity stats**: attach a `StatSet` as a component to any entity that
  needs its own values: player, mob, vehicle, machine, settlement, or any
  other author-defined subject.

Every `StatSet` holds the registered stats without extra steps: a set
inserted on an entity receives the stats registered at that moment, at their
defaults, and a stat registered later reaches the `StatSet` resource and
every `StatSet` component before the next `Update` (with `VoxelStatsPlugin`
or `PlayerPlugin`). Stored values are never overwritten.

```rust
use bevy::prelude::*;
use bevy::ecs::message::{MessageReader, MessageWriter};
use voxel_framework::prelude::*;

fn register_stats(mut registry: ResMut<StatRegistry>) {
    registry
        .register(
            StatDefinition::new("oxygen", 100.0)
                .named("Suit Oxygen")
                .bounds(0.0, 100.0)
                .threshold(15.0)
                .tag("space_suit")
                .attribute("ui_hint", "bar"),
        )
        .expect("stat id should be unique");
}

fn spawn_subject(mut commands: Commands) {
    commands.spawn(StatSet::new());
}

fn space_tick(
    registry: Res<StatRegistry>,
    mut values: ResMut<StatSet>,
    mut changed: MessageWriter<StatChanged>,
) {
    drain_stat("oxygen", 1.5, &registry, &mut values, &mut changed)
        .expect("oxygen should be registered");
}

fn react_to_stats(mut changed: MessageReader<StatChanged>) {
    for event in changed.read() {
        if event.id.as_str() != "oxygen" {
            continue;
        }
        if event.crossed_down(15.0) {
            println!("Low oxygen!");
        }
        if event.reached_min() {
            println!("Out of oxygen!");
        }
    }
}

App::new()
    .add_plugins(MinimalPlugins)
    .add_plugins(VoxelStatsPlugin)
    .add_systems(Startup, (register_stats, spawn_subject).chain())
    .add_systems(Update, (space_tick, react_to_stats).chain());
```

Run the headless stats example:

```sh
cargo run --example stats_definitions
```

Like content snapshots, `StatRegistry::snapshot()` and `StatSet::snapshot()`
return deterministic serializable data for docs, tooling, manifests, or AI
inspection.

Use read helpers when you want to inspect state without changing it:

<!-- snippet-params: values: &StatSet, registry: &StatRegistry -->
```rust
let oxygen_ratio = values.normalized("oxygen", &registry)?;

if values.is_at_or_below_percent("oxygen", 0.15, &registry)? {
    // Author-defined reaction: update UI, trigger rules, emit effects, etc.
}
```

Use `set_stat`, `add_stat`, `drain_stat`, and `fill_stat` when a Bevy system
wants to emit a `StatChanged` message. They emit only when the clamped value
actually changes.

Each `StatChanged` lists in `crossings` the bounds the change reached
(`StatMark::Min`, `StatMark::Max`) and the thresholds it crossed
(`StatMark::Threshold`, registered with `StatDefinition::threshold`), with
the direction (`StatDirection::Down` or `Up`), in the order the value passed
them. `reached_min()`, `reached_max()`, `crossed_down(t)` and `crossed_up(t)`
answer the usual questions. Because a stat drained while already at its
minimum does not change, `reached_min()` is reported once: a game reacts to
"the oxygen ran out" without comparing values before and after. The
framework gives a threshold no meaning; `StatDefinition::thresholds()` reads
them, for example to style the author's own UI. If you only need a plain data mutation, `StatSet::set`,
`StatSet::add`, `StatSet::drain`, and `StatSet::fill` remain available and do
not depend on Bevy message writers. If a reader must react in the same update as
the writer, order it after the writer with `.chain()` or explicit Bevy system
ordering.

## Author-defined Effects

`VoxelEffectsPlugin` initializes two empty resources:

- `EffectRegistry` — the catalog of effects the game author chooses to define.
- `ActiveEffectSet` — runtime active effects, usable globally or as an entity
  component.

It is not a potion system. The plugin intentionally registers **no** poison, speed,
regeneration, low-oxygen, buff/debuff taxonomy, or player-specific behavior.
Those are game decisions. The framework only provides ids, durations, stacks,
metadata, tags, deterministic snapshots, and optional Bevy lifecycle messages.

```rust
use bevy::prelude::*;
use bevy::ecs::message::{MessageReader, MessageWriter};
use voxel_framework::prelude::*;

fn register_effects(mut registry: ResMut<EffectRegistry>) {
    registry
        .register(
            EffectDefinition::new("low_oxygen")
                .named("Low Oxygen")
                .duration_secs(10.0)
                .max_stacks(3)
                .tag("space_suit")
                .attribute("ui_hint", "warning"),
        )
        .expect("effect id should be unique");
}

fn apply_effects(
    registry: Res<EffectRegistry>,
    mut active: ResMut<ActiveEffectSet>,
    mut applied: MessageWriter<EffectApplied>,
) {
    apply_effect("low_oxygen", &registry, &mut active, &mut applied)
        .expect("effect should be registered");
}

fn tick_active_effects(
    mut active: ResMut<ActiveEffectSet>,
    mut expired: MessageWriter<EffectExpired>,
) {
    tick_effects(1.0, &mut active, &mut expired);
}

fn react_to_effects(
    mut applied: MessageReader<EffectApplied>,
    mut expired: MessageReader<EffectExpired>,
) {
    for event in applied.read() {
        println!("Applied {}", event.id);
    }
    for event in expired.read() {
        println!("Expired {}", event.id);
    }
}

App::new()
    .add_plugins(MinimalPlugins)
    .add_plugins(VoxelEffectsPlugin)
    .add_systems(Startup, register_effects)
    .add_systems(
        Update,
        (apply_effects, tick_active_effects, react_to_effects).chain(),
    );
```

Attach `ActiveEffectSet::new()` to entities when the effect scope belongs to a
specific subject:

```rust
commands.spawn((MyMob, ActiveEffectSet::new()));
```

Read-side helpers keep gameplay and UI code registry-free once an effect is
active:

<!-- snippet-params: active: &ActiveEffectSet -->
```rust
if active.is_active("low_oxygen") {
    let stacks = active.stacks("low_oxygen");
    let remaining = active.remaining_secs("low_oxygen");
    let ratio = active.remaining_ratio("low_oxygen");
}
```

Run the headless effects example:

```sh
cargo run --example effect_definitions
```

Like content and stats snapshots, `EffectRegistry::snapshot()` and
`ActiveEffectSet::snapshot()` return deterministic serializable data for docs,
tooling, manifests, or AI inspection. Active effect snapshots include both the
initial duration and current remaining duration for timed instances.

## Author-defined Retained HUD

`VoxelHudPlugin` is an explicit, non-generic presentation plugin. It is not
included in `UiPlugin`, `VoxelCorePlugin<V>`, or `VoxelPlugin<V>`, and it does
not require gameplay plugins or optional Cargo features:

```rust
App::new()
    .add_plugins(DefaultPlugins)
    .add_plugins(VoxelHudPlugin)
    .add_systems(Startup, register_hud)
    .add_systems(
        Update,
        publish_hud_values.in_set(HudSystemSet::Publish),
    );
```

Authors register neutral text, bar, icon, and bounded-segment definitions in
`HudRegistry`, then publish screen-ready `HudValue`s through `HudValueSet`.
`HudSystemSet::Publish` is the same-frame boundary before retained
reconciliation and rendering. Missing or mismatched values hide safely or use a
compatible author fallback, with transition-deduplicated `HudDiagnostic`
messages instead of panics.

An element's style can follow a value without replacing its definition:
`HudElementDefinition::style_when(condition, style)` lays a
`HudStyleOverride` over the element's own style while a `HudStyleCondition`
holds: a published `Bool` is true (`flag`), or the clamped ratio of a
published `Scalar` is below or at least a threshold (`ratio_below`,
`ratio_at_least`).

`HudRegistry::snapshot()` and `HudValueSet::snapshot()` provide deterministic,
id-ordered inspection. They are not a persistence format or JSON/config DSL.
The plugin coexists with `UiPlugin` and custom Bevy UI, so custom overlays can
migrate element by element: keep game-owned queries, explicitly publish neutral
view values, verify each retained replacement, then remove the old entity.

Colors in `HudTheme` and `HudStyleOverride` are `[r, g, b, a]` in sRGB with
straight alpha, like every `[f32; 4]` color of the UI configuration (loading
screen, pickup notifications, hotbar, crosshair) and like
`VoxelType::color`: one palette can be passed as it is everywhere. Themes
that take a Bevy `Color` (pause menu, loading screen bar, text shadow) say
their space in the type.

There are no reserved ids, vertical presets, automatic stats/effects/content
bridges, player discovery, gameplay thresholds, rules, or interactions. See the complete
[HUD guide](docs/hud.md) and run the headless example, which needs only the
`ui` feature:

```sh
cargo run --example hud
cargo run --no-default-features --features ui --example hud
```

## Visor HUD Mode

The HUD is flat by default. `HudMode::Visor` draws it in perspective instead,
as if projected on the inside of a helmet visor. It is one resource, read
every frame, so it can be inserted at startup or changed while the game runs;
the next frame shows the change, without rebuilding the HUD:

```rust
app.insert_resource(HudMode::Visor(VisorHudConfig {
    hotbar_curve: -0.5,
    slot_gap: Some(0.12),
    side_tilt_deg: 16.0,
    ..default()
}));
```

`VisorHudConfig::default()` draws exactly like the flat mode. Lengths are
relative to the slot size or the viewport, so the look is the same at any
resolution:

| Field | Unit | Range | Default | Effect |
|---|---|---|---|---|
| `hotbar_tilt_deg` | degrees | −30 to 60 | `0` | Leans the hotbar and its label back (positive) or forward (negative) around the bottom edge of the slot row |
| `hotbar_curve` | slot sizes | −1 to 1 | `0` | Bends the hotbar into an arc: positive raises the ends, negative lowers them; each slot stays tangent to the arc |
| `slot_gap` | slot sizes | 0 to 0.4 | `None` | Space between slots; `None` keeps `HotbarUiConfig::slot_gap` |
| `side_tilt_deg` | degrees | 0 to 45 | `0` | Turns the left and right panels towards the centre around the screen border; the right side mirrors the left |
| `perspective` | viewport widths | 0.5 to 3 | `1` | Distance of the virtual eye; smaller values exaggerate the tilts |
| `panel_backdrop_alpha` | alpha | 0 to 0.5 | `None` | Opacity of side-panel backgrounds; `None` keeps each panel's own colour |

Values outside a range are clamped; values that are not finite count as the
default. A negative `hotbar_curve` lowers the end slots by up to one slot size,
and the hotbar sits 16 px above the bottom edge by default. With 50 px slots,
the end slots start to cross the edge below about −0.32; raise the hotbar
with `HotbarPlacement` (see "Inventory-backed hotbar") to leave them room. The HUD has three zones: the hotbar with its held-item label at the
bottom, and the left and right edges, which hold the retained HUD elements on
the left or right `HudAnchor`s and the pickup notifications when they are
anchored to a side. Centre anchors, the crosshair and the menus stay flat. A
game's own panel (a chat, a list of effects) joins a zone with the
`VisorHudZone` component.

The mode is purely presentational: the elements, the slot count and the
selection are the same in both modes. Pointer hit-testing follows what is
drawn, because each element is drawn with an affine transform that Bevy also
uses to test the pointer. Each element gets the local approximation of the
zone's perspective at its own centre, so text stays the engine's own text.
Automation screenshots show the HUD as drawn, and `ui_list` reports the box
around each element as drawn.

Edges stay smooth in perspective. Bevy blends the edge of a UI node only
inside the node's own rectangle, which is enough while the edge lies on a
pixel border but not once the node is turned. For the elements the visor
turns or scales, the framework therefore draws each plain background from a
rectangle one screen pixel larger with the shape inset by the same amount,
and each square border as up to four such strips, so the whole edge is
blended. While anything is drawn in perspective, the glyph atlases of
smoothed fonts are sampled linearly, also in a game that uses
`ImagePlugin::default_nearest()` for its pixel-art textures. Images (item
icons) and borders with rounded corners keep Bevy's own drawing. Nothing
changes in the flat mode.

`HudMode` and `VisorHudConfig` are `serde` data with defaults for missing
fields, so a game can keep them in its own data files; the framework reads no
file for them. To let the player change a parameter, register it as a game
setting; `SettingsPlugin` shows and saves it, and the value is copied into the
visor configuration:

```rust
let (min, max) = VisorHudParam::SideTiltDeg.range();
app.register_visor_setting(
    VisorHudParam::SideTiltDeg,
    SettingDef::stepper("visor.side_tilt", "Visor side tilt", min, max, 2.0, 0.0),
);
```

`cargo run --example visual_check -- --hud-panels --visor --visor-curve -0.5
--visor-gap 0.12 --visor-side 16` shows it; `V` switches between flat and
visor. Add `--hotbar-bottom 80` to raise the hotbar and `--nearest-images`
to draw with nearest-texel sampling as pixel-art games do.

## World Configuration

The framework reads `world.toml` from the working directory at startup via `WorldConfigPlugin` (included in `VoxelPlugin`). If the file is absent or malformed, all values fall back to their defaults.

The bundled examples also reopen a saved world from `worlds/<name>/world.json` (see [world.json](#worldjson) below).

### world.toml format

```toml
world_name = "world"
seed = 42
spawn_position = [0.0, 0.0, 0.0]
load_distance = 150.0
unload_distance = 200.0
```

Every key is optional; the values above are the defaults. `WorldConfigPlugin`
itself applies only `load_distance` and `unload_distance` (to `ChunkManager`).
The other keys are data for the game: `world_name` is recorded in the world
manifest and is usually passed to `WorldStorage` to name the world's folder,
and `seed` and `spawn_position` are read by the game's own systems. A
generator with settings of its own reads its own section of the same file:
the asteroid generator reads `[asteroids]` (see below); `WorldConfig` ignores
it.

Lighting and the sky are not configured here: insert `SceneLightingConfig`
(see [Lighting](#lighting)) and `SkyboxConfig`. A `world.toml` written for
an older version may still have `[lighting]` or `[skybox]` sections; they
are ignored.

### world.json

`WorldManifestPlugin` writes `world.json` in the world directory chosen by
`WorldStorage` on the first start of a world, from `WorldConfig`, and never
overwrites it. `WorldConfig::from_storage(&storage)` reads it back. The file is a read
contract: it holds exactly `schema_version` (2), `world_name`, `seed`,
`spawn_position`, `load_distance` and `unload_distance`, and
`from_storage` restores all of them, so a reopened world gets the
configuration it was created with. Game data (the voxel palette, items,
drops, recipes) and generator settings are not saved there; the game
supplies them at startup. A version-1 file still reads.

```rust
App::new()
    .add_plugins(WorldManifestPlugin)
    .insert_resource(WorldConfig::from_storage(&WorldStorage::new("worlds", "survival")));
```

`WorldConfig` is inserted as a Bevy resource after loading and can be read in any system:

```rust
fn my_system(config: Res<WorldConfig>) {
    println!("world seed: {}", config.seed);
}
```

### Building the asteroid generator from config

With the `asteroid` feature, `AsteroidConfigToml` reads the `[asteroids]`
section of a TOML file (every key optional; its own `seed`, not the top-level
one) and builds an `AsteroidGenerator`:

```toml
[asteroids]
seed = 42
count = 20
min_radius = 15.0
max_radius = 40.0
```

<!-- snippet-features: asteroid -->
```rust
use std::sync::Arc;
use voxel_framework::generator::asteroid::{AsteroidConfigToml, AsteroidVoxel};
use voxel_framework::prelude::*;

fn setup(mut commands: Commands) {
    let generator = AsteroidConfigToml::from_file("world.toml")
        .unwrap_or_default()
        .build_generator();
    commands.insert_resource(GeneratorResource::<AsteroidVoxel> {
        generator: Arc::new(generator),
    });
}
```

The `WorldConfigPlugin` is registered automatically by `VoxelPlugin`. To add it standalone:

```rust
use voxel_framework::world::WorldConfigPlugin;

App::new()
    .add_plugins(WorldConfigPlugin)
    .run();
```

### Partial drop collection

With `DropsPlugin<V, I>`, collection inserts only what the primary inventory can
accept. A drop of three units arriving with room for one adds one unit and emits
one `ItemPickedUp<I>` message with `count = 1`; the same drop entity keeps two
units. When space becomes available, those two can be collected and the entity
is removed. Subsequent frames do not repeat the collection.

If the inventory accepts nothing, no pickup message is emitted and the entire
drop remains available until collection or its normal expiry. These rules use
the existing inventory capacity and quantity contracts; they introduce no stack
limit or inventory API change.

### Drops made by the game

A broken voxel is not the only source of drops. `spawn_dropped_item` puts
items into the world as the same kind of drop: drawn by `DropVisualPlugin<I>`,
attracted, collected and expired like any other.

```rust
use bevy::prelude::*;
use voxel_framework::prelude::*;

fn reward(mut commands: Commands) {
    spawn_dropped_item(&mut commands, DefaultItem::IronOre, 3, Vec3::new(8.0, 20.0, 8.0));
}
```

`DroppedItem::new(item, count)` is the same drop as a component, for a spawn
with more components. Both use `DROP_SPAWN_VELOCITY` (a small upward bounce)
and `DROP_LIFETIME_SECS` (60 seconds); the fields of `DroppedItem` are public
when a drop needs other values.

#### How long drops stay

`DropLifetime` is the one duration for every item lying in the world. No
plugin inserts it; without it a drop lasts 60 seconds.

```rust
use bevy::prelude::*;
use voxel_framework::prelude::*;

App::new()
    .add_plugins(DropsPlugin::<DefaultVoxel, DefaultItem>::new())
    // Ten minutes, whatever left the item there.
    .insert_resource(DropLifetime::new(600.0));
```

While the resource exists it applies to the drops of a broken voxel, to
`spawn_dropped_item` and to the drops of a death (below), so they all last
the same. `DropLifetime::forever()` never expires a drop. The value is read
when a drop appears: a change applies to later drops, and a drop already in
the world keeps the time it has left. A `DroppedItem` the game spawns itself
keeps the `lifetime` it was built with.

`DeathDropsPlugin<I>` uses this for what a player carried. It is not part of
any bundle: add it when death should cost the inventory.

```rust
use bevy::prelude::*;
use voxel_framework::prelude::*;

App::new()
    .add_plugins(PlayerPlugin::<DefaultVoxel>::new())
    .add_plugins(DropsPlugin::<DefaultVoxel, DefaultItem>::new())
    .add_plugins(DeathDropsPlugin::<DefaultItem>::new())
    .insert_resource(DeathDropsConfig {
        lifetime: 600.0,      // seconds; the default is an ordinary drop: 60
        velocity: Vec3::ZERO, // the default is the ordinary upward bounce
    });
```

`DeathDropsConfig::lifetime` is for drops of a death that last differently
from the others, and it is not used while a `DropLifetime` exists. For one
duration everywhere, insert `DropLifetime` and leave this field alone.

On each respawn, every occupied hotbar slot of the `PlayerInventory`, and its
equipment slot, becomes one drop at the place of death and the slot is
emptied; the number of slots and the hotbar selection stay. The drops appear after the player was moved, so they
are not collected back at once, unless the player died within pickup range of
its spawn point. Drops are not saved to disk: they are lost when the game
closes, like every other drop.

## Inventory and Crafting

With `items`, `Inventory<I>`, `ContainerComponent<I>` and `PlayerInventory<I>`
(over its hotbar slots) implement `Container<I>` using the ordinary Rust API. With `crafting`, recipe input and
output quantities are aggregated by `ItemType` equality in first-occurrence
order, not by serialized bytes. Zero quantities are ignored, empty recipes are
allowed, and positive default/`is_empty()` items or totals above `u32::MAX` make
a recipe invalid. `can_craft` checks ingredients only, not output capacity.

Built-in containers stage consumption and production privately, then commit
only a complete exchange. Capacity is evaluated **after consumption**, so an
ingredient can free a slot for a different output. Failed exchanges leave the
inventory unchanged. Live stacks must be positive and non-empty, and each
item's aggregate quantity must fit `u32`. The fields of `Inventory` are
private: `capacity()` is fixed at construction, `slots()` and `slot(i)` read,
and `set_slot`, `take_slot` and `remove_from_slot` write, rejecting an invalid
stack with `InventorySlotError` and changing nothing. `add` returns all
unaccepted quantities, including representational overflow.

An item can limit how many units one slot holds by overriding
`ItemType::max_stack` (default `u32::MAX`, which keeps every unit in one
slot):

<!-- snippet-impl: MyItem -->
```rust
fn max_stack(&self) -> u32 {
    match self {
        MyItem::Ore => 64,
        MyItem::Pickaxe => 1,
        _ => u32::MAX,
    }
}
```

`Inventory::add` tops up the stacks of that item, opens new slots for the
rest and returns what does not fit, so an inventory can fill up: pickup leaves
the remainder of a drop in the world, and a crafting exchange whose output
needs more slots than there are fails without changing anything. The limit
applies when items are added; a stack already above it, for example from a
file saved with a higher limit, is kept and receives nothing more.

Custom containers can opt into the defaulted method
`Container::try_exchange_atomic(&mut self, remove: &[(I, u32)], add: &[(I, u32)])`
returning `Option<Result<(), ContainerExchangeError>>`. `None` and `Some(Err(_))`
must not mutate; `Some(Ok(()))` means the entire exchange completed. The neutral,
public `#[non_exhaustive]` error is available through `items` and the prelude:
`InvalidRequest`, `InvalidContainer`, `InsufficientItems`, and `CapacityExceeded`.
No new trait bounds or mandatory methods are required.

`try_craft` keeps its three errors: invalid requests/recipes become
`InvalidRecipe`, missing ingredients become `InsufficientIngredients`, and
invalid containers or output-capacity failures become `InventoryFull`.
Legacy containers returning `None` use a conservative **non-atomic fallback**:
it checks current space without crediting slots that consumption might free,
deduplicates requests, and checks actual removal/addition returns. It stops on
the first failure, never reports false success, and does not invent rollback.
Such a failure **may leave partial consumption or production**; implement the
atomic hook when all-or-nothing crafting is required.

### Inventory JSON persistence

`save_player_inventory(&inventory, path)` writes a `PlayerInventory`:
`{"format": 2, "hotbar": [...], "equipment": ...}`, one entry per hotbar slot,
each `null` or `{ "item_byte", "count" }`. `load_player_inventory(path, &layout)`
reads that file and also the file `save_inventory` wrote from a former primary
container. A stack keeps its slot when its index is below the hotbar size;
the others are added to the hotbar and what finds no room is returned in
`LoadedPlayerInventory::overflow`, for the game to put in a container of its
own or drop. No item is lost. A framework older than 0.15 cannot read the new
file.

`save_inventory` and `load_inventory` keep their existing signatures and JSON
schema, for general containers. Saving a malformed source returns an `InvalidInput` I/O error. Loading
rejects a capacity/slot-length mismatch or per-item aggregate overflow with
`InvalidData`; malformed JSON is also an error. Zero-count entries and item
bytes decoded as unknown/default/`is_empty()` become `None` at the same indexes.
Valid holes, duplicate stacks, and slot order are preserved, including
zero-capacity inventories. No save migration or arbitrary capacity ceiling is
introduced.

Saving serializes first and then writes through the same atomic writer as
every other file the framework saves: a sibling temporary file next to the
target, existing `Permissions` applied, synced, and renamed over the
destination. Any failure before replacement preserves the previous bytes and
cleans up the temporary file; there is no delete-old-first or direct write
fallback. A new file gets the default permissions of the platform, like the
rest of the world's files. Existing symlinks are followed while preserving the
link; dangling symlinks, non-regular or read-only targets, and multiply
hard-linked files on Unix are rejected.

These guarantees concern whole-file visibility and pre-replacement failure,
**not universal power-cut durability**. Existing `Permissions` are preserved,
but ownership, ACLs, extended attributes, and protection against hostile parent
namespace races are not guaranteed. Concurrent successful writers leave one
whole last-writer snapshot, not transaction isolation. The same rules apply
to chunk files, `player_data.json`, `settings.json` and `world.json`; the
inventory functions do not add automatic game-state saving.

## Persistence

`PersistencePlugin` wires chunk auto-save into the Bevy game loop. Only chunks whose voxels or state bytes changed are written: after an edit, the next `ChunkModified` event saves the chunk in binary format, and a chunk that still has unsaved changes is saved when it streams out of range (save-on-unload). Generated terrain that nobody edited is never written; it is generated again the next time it loads.

```rust
use voxel_framework::prelude::*;

App::new()
    .add_plugins(PersistencePlugin::<DefaultVoxel>::new());
```

Use a custom voxel type the same way:

```rust
App::new()
    .add_plugins(PersistencePlugin::<MyVoxel>::new());
```

### Where a world is stored

`WorldStorage` is the one place where a game chooses where its world is stored. Every plugin that reads or writes world files uses it:

| File | Written by |
|---|---|
| `{root}/{world}/chunks/chunk_X_Y_Z.bin` | `PersistencePlugin<V>` |
| `{root}/{world}/player_data.json` | `PlayerPlugin<V>` |
| `{root}/{world}/settings.json` | `SettingsPlugin` |
| `{root}/{world}/world.json` | `WorldManifestPlugin` |

The default is the root `worlds` and the world `world`, relative to the working directory. Insert the resource once while building the app, before or after the plugins; they initialize the default only when none is present:

```rust
App::new()
    .add_plugins(PersistencePlugin::<DefaultVoxel>::new())
    .add_plugins(PlayerPlugin::<DefaultVoxel>::new())
    // Chunks, player data and settings of "survival" go to /data/my_game/survival/.
    .insert_resource(WorldStorage::new("/data/my_game", "survival"));
```

A launcher can point the root anywhere, and a test can use a temporary directory: `WorldStorage::new(temp_dir.path(), "test")`. `WorldStorage::disabled()` stores nothing: chunks are generated and never restored or saved, the player spawns at `PlayerConfig::spawn_position`, settings keep their configured values and no manifest is written.

The plugins read the resource at startup. A `WorldStorage` inserted later by a game system is not seen by the startup loads.

### Overriding PersistenceConfig

`PersistenceConfig` turns chunk persistence on and controls whether auto-save is active. `PersistencePlugin` installs its defaults when it is added, so insert your override after the plugin:

```rust
use voxel_framework::world::PersistenceConfig;

App::new()
    .add_plugins(PersistencePlugin::<DefaultVoxel>::new())
    .insert_resource(PersistenceConfig { auto_save: false });
```

| Field | Default | Description |
|---|---|---|
| `auto_save` | `true` | Save chunks with unsaved changes, on `ChunkModified` and on unload, to `WorldStorage::chunks_dir()` |

On load, the generator pipeline's background task calls `try_load_chunk` first. If a saved file exists for a given coordinate it is restored and generation is skipped; no chunk file is read on the main thread. A restored chunk is not written back until it is edited again.

### How files are written

Every file the framework saves (chunk files, `player_data.json`, `settings.json`, `world.json`, automation reports) is written to a temporary file next to it (`.{name}.{pid}.{n}.tmp`), synced, and then renamed over the old file. A crash or a failed write leaves the previous file as it was; a temporary file left behind by a crash is ignored when loading. Failures are logged as `warn!` / `error!` events of the `tracing` crate, the macros `bevy::log` re-exports, so Bevy's `LogPlugin` filter controls them without the framework turning on Bevy's `bevy_log` feature. `save_spawn_position` and `PersistedSettings::save_to` return an `std::io::Result<()>`.

A chunk file starts with the four bytes `VXCH` and a format version byte (`1`), followed by one voxel byte per voxel, one state byte per voxel and, when the chunk has exposed faces, the `XFAC` section. Files written before 0.15 have no header and still load; files written by 0.15 cannot be read by older versions.

`Chunk::is_dirty()` reports whether a chunk has unsaved changes. `Chunk::set` and `Chunk::set_state` track them for you, and the voxel and state arrays cannot be written any other way. Edit loaded chunks through `VoxelEdits` (see [Editing voxels](#editing-voxels)) so the edit is also remeshed and recorded.

## Meshing budget

Chunk meshes are built on the main thread. When a whole region finishes loading at once (the initial load, or flying fast into unloaded terrain), thousands of chunks ask for a mesh in the same frame. `ChunkMeshBudget` bounds how many are built per frame; the rest wait in `PendingChunkMeshes` and are built on the following frames, nearest to the viewer first.

```rust
use voxel_framework::prelude::*;

App::new()
    .add_plugins(VoxelPlugin::<DefaultVoxel>::new())
    // Default is 64 meshes per frame.
    .insert_resource(ChunkMeshBudget::new(32));
```

| Value | Effect |
|---|---|
| `ChunkMeshBudget::default()` | 64 meshes per frame |
| `ChunkMeshBudget::new(n)` | `n` meshes per frame: lower means shorter frames and slower fill-in |
| `ChunkMeshBudget::UNLIMITED` | Everything in the frame it was requested (the behavior before this budget existed) |

Only chunks that reach the mesher count against the budget. All-air chunks and chunks that were unloaded meanwhile are skipped at a small fraction of the cost (up to 16 of them per unit of budget each frame). `PendingChunkMeshes::len()` tells how many chunks are still waiting, and `MeshSystems` is the system set to order after if you want to read it for the current frame.

A voxel edit on a chunk border asks for two chunks to be remeshed. With a very small budget, or in the middle of a backlog, the two can be rebuilt on different frames.

## LOD System

Chunks have two discrete detail levels driven by distance from the viewer. The `ChunkLod` component on each chunk entity tracks the current level and is updated every frame by `lod_update_system`.

| LOD level | Distance from viewer | Greedy-mesh step | Detail |
|---|---|---|---|
| `0` | < 200 units | 1 | Full |
| `1` | >= 200 units | 2 | Half |

When the level changes, a `ChunkModified` event is emitted so the mesh system regenerates the geometry at the new step size.

**Hysteresis** prevents oscillation at boundaries: the viewer must move 5 world units past the 200-unit threshold before the LOD level changes, avoiding rapid mesh rebuilds when the viewer hovers near a distance boundary.

`compute_lod`, `compute_lod_with_hysteresis` and `lod_to_step` are public in `voxel_framework::mesh::lod` (not in the prelude) if you need to query LOD directly:

<!-- snippet-params: chunk_pos: Vec3, viewer_pos: Vec3 -->
```rust
use voxel_framework::prelude::*;

// chunk_pos is the world-space position of the chunk (e.g. from chunk_center())
let lod: u8 = voxel_framework::mesh::lod::compute_lod(chunk_pos, viewer_pos);
let step: usize = voxel_framework::mesh::lod::lod_to_step(lod);
```

## Occlusion Culling

`OcclusionPlugin` hides any chunk whose six face-adjacent neighbors are all fully solid. Because none of that chunk's border faces are visible, its mesh is set to `Visibility::Hidden` automatically and restored when a neighbor changes.

`VoxelCorePlugin<V>` and `VoxelPlugin<V>` already include it; adding it a second time makes Bevy panic. A game that composes the engine plugins itself adds it once:

```rust
use voxel_framework::prelude::*;

App::new()
    .add_plugins(DefaultPlugins)
    .add_plugins(OcclusionPlugin::<DefaultVoxel>::new());
```

You can also query occlusion directly without the plugin:

<!-- snippet-params: coord: IVec3, manager: Res<ChunkManager>, chunks: Query<&Chunk<DefaultVoxel>> -->
```rust
use voxel_framework::prelude::*;
use voxel_framework::world::is_chunk_occluded;

let occluded = is_chunk_occluded::<DefaultVoxel>(coord, &manager, &chunks);
```

## Input Bindings

Every built-in system that reacts to a key or a mouse button reads an
`InputAction` through the `InputBindings` resource. The plugins whose
systems read actions initialize it with the defaults below; a game changes
it at any time, and the change applies from the next frame:

```rust
fn bindings(mut bindings: ResMut<InputBindings>) {
    bindings.set(InputAction::MoveForward, [KeyCode::KeyW, KeyCode::ArrowUp]);
    bindings.add(InputAction::Jump, KeyCode::KeyJ);   // keeps Space
    bindings.set(InputAction::Mine, [KeyCode::KeyF]); // no longer the left button
    bindings.clear(InputAction::ToggleDebugOverlay);  // nothing opens it
    bindings.scroll_wheel_selects_hotbar = false;
}
```

| Action | Default | Read by |
|---|---|---|
| `MoveForward` / `MoveBackward` / `MoveLeft` / `MoveRight` | `W` / `S` / `A` / `D` | player movement |
| `Jump` (walking), `Ascend` (flight) | `Space` | player movement |
| `Sprint` (walking), `Descend` (flight) | `ShiftLeft`, `ShiftRight` | player movement |
| `Crouch` | `ControlLeft`, `ControlRight` | player movement |
| `RollLeft` / `RollRight` | `Q` / `E` | player look (roll, or anchor switch) |
| `Mine` | left mouse button | `MiningInputPlugin` |
| `Place` | right mouse button | `PlacementInputPlugin` |
| `HotbarSlot(0)` … `HotbarSlot(8)` | `Digit1` … `Digit9` | `HotbarPlugin` |
| `HotbarNext` / `HotbarPrevious` | nothing (the wheel does it) | `HotbarPlugin` |
| `Pause` | `Escape` | pause menu, crafting menu (close), cursor release without the pause menu |
| `CaptureCursor` | left mouse button | `player_cursor_system` |
| `ToggleCrafting` | `C` | crafting menu |
| `ToggleDebugOverlay` | `F3` | debug overlay |

An action is pressed when any of its bindings is. Actions that share a
default key (`Jump` and `Ascend`, `Mine` and `CaptureCursor`) are separate so
that one can be rebound without the other. The wheel is an axis, not a
button: `scroll_wheel_selects_hotbar` turns its hotbar selection off. Mouse
look is not an action. Bindings are keyboard keys and mouse buttons only, and
they are not saved.

A game's own systems read actions with the `ActionInput` system parameter:

```rust
fn jump_sound(input: ActionInput, mut sfx: MessageWriter<SfxRequest>) {
    if input.just_pressed(InputAction::Jump) {
        // ...
    }
}
```

### Interaction camera

Mining, placement and the crosshair target cast their ray from the one entity
with the `InteractionCamera` component, whatever other cameras exist (a
minimap, a portrait, a render-to-texture view). `PlayerPlugin` puts it on the
player camera. A game that spawns its own camera adds it there:

```rust
commands.spawn((Camera3d::default(), InteractionCamera, Transform::default()));
```

Without it (or with two), `mining_input_system`, `placement_input_system` and
`crosshair_target_system` do nothing, and each logs one warning when a
`Camera3d` exists. The automation `camera_teleport` and `camera_look_at`
steps move the interaction camera too when there is one.

## Editing voxels

Every edit of a loaded chunk goes through one path that writes the voxel,
marks the chunk dirty (so it is saved), updates the record of
[faces exposed by edits](#faces-exposed-by-mining) and sends `ChunkModified`
for the chunk and for the loaded neighbours whose border the voxel touches,
so they are remeshed. Mining, placement and `set_voxel_at` use it.

A game system takes the `VoxelEdits<V>` system parameter. Voxels are
addressed by world-voxel coordinate (the integer cell containing a world
position):

```rust
fn dig_a_hole(mut edits: VoxelEdits<DefaultVoxel>) {
    // Returns the voxel that was there, or None when its chunk is not loaded.
    edits.set(IVec3::new(4, 10, -2), DefaultVoxel::Air);

    // A batch remeshes each touched chunk once and returns how many voxels changed.
    edits.set_many((0..4).map(|y| (IVec3::new(4, 9 - y, -2), DefaultVoxel::Air)));

    // Reads go through the same parameter.
    let below = edits.get(IVec3::new(4, 5, -2));
}
```

Writing the value already stored changes nothing and sends nothing. Code that
already holds `Res<ChunkManager>`, a `Query<&mut Chunk<V>>` and a
`MessageWriter<ChunkModified>` calls the pure functions `edit_voxel` and
`edit_voxels` instead.

`Chunk::set` only writes the voxel: it is for chunks that are not in the world
yet (generators, chunk construction). On a loaded chunk it bypasses the edit
path, so the change is saved but not remeshed and not recorded.

## Mining & Placement

Both systems are pure-function APIs — no hidden Bevy systems are injected. Register the plugins to initialize resources and messages, then call the free functions from your own systems.

```rust
App::new()
    .add_plugins(MiningPlugin)
    .add_plugins(PlacementPlugin);
```

### Mining

`tick_mining` is called every frame while the mine button is held. It accumulates elapsed time against `MiningConfig::break_time` times the hardness of the voxel, emits `MiningProgress` each frame, and emits `VoxelBroken` (plus `ChunkModified` to trigger remeshing) when the voxel breaks.

Hardness and mining level are game data in the block registry, and tool level and speed in the item registry (`VoxelContentPlugin<V>`, `ItemContentPlugin<I>`):

```rust
fn register_mining_data(
    mut blocks: ResMut<BlockRegistry<MyVoxel>>,
    mut items: ResMut<ItemRegistry<MyItem>>,
) {
    blocks.register(BlockDefinition::new("stone", MyVoxel::Stone).hardness(3.0).mining_level(1)).unwrap();
    items.register(ItemDefinition::new("iron_pickaxe", MyItem::IronPickaxe).tool(2, 4.0)).unwrap();
}
```

A voxel without a definition has hardness `1.0` (`0.0` is unbreakable) and mining level `0`; an item without one mines like a bare hand (level `0`, speed `1.0`). Without the registries, every solid voxel breaks in `break_time` with anything. The built-in palettes ship their numbers as definitions the game registers itself: `DefaultVoxel::block_definitions()`, `AsteroidVoxel::block_definitions()` (feature `asteroid`), `DefaultItem::item_definitions()`.

```rust
fn my_mining_system(
    time: Res<Time>,
    mut state: ResMut<MiningState>,
    config: Res<MiningConfig>,
    manager: Res<ChunkManager>,
    mut chunks: Query<&mut Chunk<DefaultVoxel>>,
    blocks: Res<BlockRegistry<DefaultVoxel>>,
    mut broken: MessageWriter<VoxelBroken>,
    mut progress: MessageWriter<MiningProgress>,
    mut modified: MessageWriter<ChunkModified>,
) {
    // Call when mine button held:
    tick_mining(target_chunk, target_local, time.delta_secs(),
        &mut state, &config, &manager, &mut chunks, &blocks,
        &mut broken, &mut progress, &mut modified);
}
```

The input adapter (`MiningInputPlugin<V, I>`) breaks one voxel per completed
action: the voxel the camera ray hits within `MiningConfig::reach` (default
`6.0` world units).

Call `stop_mining` when the button is released to reset progress:

<!-- snippet-params: mut state: ResMut<MiningState> -->
```rust
stop_mining(&mut state);
```

Override break time and the adapter's reach via `MiningConfig`:

```rust
app.insert_resource(MiningConfig { break_time: 2.0, reach: 4.0 });
```

#### Area mining

`AreaMiningPlugin` is an opt-in Gameplay plugin, in no bundle. With it, the
input adapter also breaks the other voxels of a `size × size` square on the
struck face, in the same frame. An odd size is centered on the mined voxel;
an even size extends from it toward the quadrant of the face the ray hit;
`0` and `1` break only the mined voxel.

```rust
app.add_plugins(AreaMiningPlugin::new(3)); // 3×3; `new(2)` is the old 2×2 patch
```

Every extra voxel is checked on its own: it breaks only when the active tool
meets its mining level (`BlockRegistry::mining_level_of`) and its hardness is
above `0.0`. Each voxel that breaks sends `VoxelBroken` and `ChunkModified`,
so it drops and remeshes like the mined one; a protected voxel stays and
sends nothing. The plugin inserts `AreaMiningConfig { size }`, which the game
may change or remove at runtime. Game code that calls `tick_mining` itself is
not affected.

### Mining progress overlay

`MiningOverlayPlugin` is an optional Default Implementation plugin that shows
how far along the targeted voxel is. It is not part of `VoxelCorePlugin` or
`VoxelPlugin`. It reads `MiningState` in `PostUpdate` and keeps one overlay
entity (`MiningOverlay`) on the voxel while it is mined; the entity is moved
when the target changes and despawned when mining stops or the voxel breaks.
The chunk mesh and the chunk material are not involved.

The framework ships no artwork: the game supplies one `StandardMaterial` per
damage stage. With no stages (the default) nothing is drawn.

```rust
fn setup_overlay(
    mut config: ResMut<MiningOverlayConfig>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    config.stages = [0.15, 0.3, 0.45]
        .into_iter()
        .map(|alpha| {
            MiningOverlayStage::new(materials.add(StandardMaterial {
                base_color: Color::srgba(0.0, 0.0, 0.0, alpha),
                alpha_mode: AlphaMode::Blend,
                unlit: true,
                ..default()
            }))
        })
        .collect();
}

app.add_plugins(MiningOverlayPlugin)
    .add_systems(Startup, setup_overlay);
```

| `MiningOverlayConfig` field | Default | Meaning |
|---|---|---|
| `visible` | `true` | `false` removes the overlay |
| `stages` | empty | Stages from least to most damaged; progress is split evenly across them |
| `mesh` | `None` | Mesh shared by the stages; `None` is a cube one voxel wide |
| `scale` | `1.002` | Uniform scale that keeps the overlay just outside the voxel faces |

A stage can carry its own mesh (`MiningOverlayStage::with_mesh`).
`voxel_framework::interaction::mining_overlay_stage(progress, stage_count)` is the
pure mapping the plugin uses, in case a game wants the same stages for sound or UI. To add components
to the overlay entity (a render layer, a shadow setting), query
`Added<MiningOverlay>`.

### Placement

`try_place_voxel` is called once when the place button is pressed. It returns `false` if the cooldown has not expired or the target voxel is already solid. `tick_placement` advances the cooldown timer and must be called every frame.

```rust
fn my_placement_system(
    time: Res<Time>,
    mut state: ResMut<PlacementState>,
    config: Res<PlacementConfig>,
    manager: Res<ChunkManager>,
    mut chunks: Query<&mut Chunk<DefaultVoxel>>,
    mut placed: MessageWriter<VoxelPlaced>,
    mut modified: MessageWriter<ChunkModified>,
) {
    // Advance cooldown every frame:
    tick_placement(time.delta_secs(), &mut state, &config);

    // Call once on button press:
    try_place_voxel(target_chunk, target_local, DefaultVoxel::Stone, face_normal,
        &mut state, &config, &manager, &mut chunks,
        &mut placed, &mut modified);
}
```

Override cooldown via `PlacementConfig`:

```rust
app.insert_resource(PlacementConfig { cooldown: 0.5 });
```

`PlacementInputPlugin<V, I>` (feature `items`) is the input adapter: on a
right-button press it places the voxel of the item in the selected hotbar slot
of the `PlayerInventory`, against the face the camera looks at within
`INTERACTION_REACH` (6 world units, the default reach of mining), and removes one item from that slot
when the voxel is placed. Which voxel an item places is game data in the item
registry:

```rust
fn register_placeable(mut items: ResMut<ItemRegistry<MyItem>>) {
    items.register(ItemDefinition::new("dirt", MyItem::Dirt).places(MyVoxel::Dirt)).unwrap();
}
```

`ItemRegistry::voxel_for::<V>(item)` reads it back. An empty slot, an item
without a voxel, a missing registry, or the cooldown place nothing and consume
nothing. The built-in block items place the `DefaultVoxel` of the same
kind (`DefaultItem::item_definitions()`). For infinite placement or another
button, leave the adapter out and call `try_place_voxel` from your own system.

## Loading Screen

`LoadingPlugin` tracks the initial chunk load and emits two message types:

- `LoadingProgress` — fired every frame while loading, carries `loaded`, `total`, and `progress` (0.0–1.0).
- `WorldReady` — fired exactly once when all chunks within `load_distance` are loaded for the first time and none of them is still waiting for its mesh (see [Meshing budget](#meshing-budget)). `LoadingProgress::progress` can therefore sit at `1.0` for a few frames before `WorldReady` arrives.

`VoxelCorePlugin<V>` and `VoxelPlugin<V>` already include it. A game that
composes the engine plugins itself adds it once:

```rust
App::new()
    .add_plugins(LoadingPlugin);
```

Detect `WorldReady` to transition out of a loading screen:

```rust
fn loading_system(mut ready: MessageReader<WorldReady>) {
    for _ in ready.read() {
        // Transition out of loading screen
    }
}
```

Drive a progress bar with `LoadingProgress`:

```rust
fn progress_system(mut progress_events: MessageReader<LoadingProgress>) {
    for ev in progress_events.read() {
        println!("Loading: {}/{} ({:.0}%)", ev.loaded, ev.total, ev.progress * 100.0);
    }
}
```

### Built-in overlay

`LoadingScreenPlugin` (part of `UiPlugin`) draws a full-screen overlay with a title and a progress bar until the world is ready. Insert its resources before `Startup` to restyle it: `LoadingScreenConfig` for the background, text color (sRGB `[r, g, b, a]`), title and whether the bar is shown, and `LoadingScreenTheme` for the colors of the bar. The font of the title is `UiFonts::display` (see [UI Fonts](#ui-fonts)):

```rust
use voxel_framework::prelude::{LoadingScreenConfig, LoadingScreenTheme};

app.insert_resource(LoadingScreenConfig {
    background_color: [0.95, 0.95, 0.92, 1.0],
    text_color: [0.1, 0.1, 0.1, 1.0],
    ..Default::default()
})
.insert_resource(LoadingScreenTheme {
    bar_color: Color::srgb(0.2, 0.2, 0.2),
    bar_background: Color::srgb(0.8, 0.8, 0.78),
});
```

| `LoadingScreenTheme` field | Default | Applies to |
|---|---|---|
| `bar_color` | `Color::srgba(0.2, 0.7, 0.3, 1.0)` | Filled part of the progress bar |
| `bar_background` | `Color::srgba(0.2, 0.2, 0.2, 1.0)` | Track behind it |

`LoadingScreenLayout` sets the lines and the size of the bar. With a
`heading`, the screen keeps that line on top and shows the progress under it;
without one it has the single line it always had.

```rust
use bevy::prelude::*;
use voxel_framework::prelude::*;

App::new()
    .insert_resource(LoadingScreenLayout {
        heading: Some("Ceres Belt".to_string()),
        status_format: "Charting the field... {percent}%".to_string(),
        status_font_size: 16.0,
        bar_width: Val::Percent(30.0),
        bar_height: Val::Px(2.0),
        ..default()
    })
    .add_plugins(LoadingScreenPlugin);
```

| `LoadingScreenLayout` field | Default | Applies to |
|---|---|---|
| `heading` | `None` | A line that stays above the progress line, in the display font |
| `heading_font_size` | `32.0` | Size of the heading |
| `status_font_size` | `32.0` | Size of the progress line |
| `status_format` | `"Loading... {loaded}/{total} chunks"` | Text of the progress line; `{loaded}`, `{total}` and `{percent}` (0 to 100) are replaced |
| `bar_width` | `Val::Px(400.0)` | Width of the bar |
| `bar_height` | `Val::Px(20.0)` | Height of the bar |
| `bar_margin_top` | `Val::Px(20.0)` | Space between the text and the bar |

The progress line shows `LoadingScreenConfig::title` until the first progress
update arrives. With a heading, the progress line uses the text font
(`UiFonts::text`) and the heading the display font.

`WorldLoadingState` is also available as a resource if you prefer polling over event handling:

```rust
fn check_ready(state: Res<WorldLoadingState>) {
    if state.ready {
        // world is loaded
    }
}
```

## Player

`PlayerPlugin<V>` adds a first-person player with capsule collision, mouse look, WASD movement, and selectable movement/look modes. The default is grounded movement with gravity and jump (`PlayerMode::Grounded { gravity: 20.0, jump_speed: 8.0 }`); six-degrees-of-freedom flight (`FreeFlightSixDof`) and anchored free flight (`FreeFlightAnchored`) are opt-in through `PlayerConfig::mode`.

```rust
use voxel_framework::player::PlayerPlugin;

App::new()
    .add_plugins(VoxelPlugin::<DefaultVoxel>::new())
    .add_plugins(PlayerPlugin::<DefaultVoxel>::new())
    .insert_resource(PlayerConfig {
        spawn_position: Vec3::new(0.0, 50.0, 150.0),
        speed: 16.0,
        ..default()
    });
```

`PlayerMovementConfig` tunes how quickly the player reaches and loses speed, and when a collision is reported:

```rust
app.insert_resource(PlayerMovementConfig {
    acceleration: 4.0,           // default 12.0; lower = slower to reach speed
    deceleration: 2.0,           // default 7.0; lower = longer coast
    impact_speed_threshold: 3.0, // default 1.0 units/s
    ..default()                  // wait_for_chunks: false
});
```

When the player runs into terrain faster than `impact_speed_threshold`, `player_resolve_collision` writes one `PlayerImpact { position, normal, speed }` message. Use it for feedback scaled by `speed`, such as a sound. Staying pressed against the surface does not repeat the message; set the threshold to `f32::INFINITY` to turn it off.

### Death and respawn

Every death ends the same way, in any `PlayerMode`: full health, the player
at `PlayerSpawnPoint`, at rest, and the world streaming around that point. The orientation is kept. The game decides what kills:

```rust
use bevy::prelude::*;
use voxel_framework::prelude::*;

// A cause of death of the game: no air left.
fn suffocate(air: Res<Air>, mut died: MessageWriter<PlayerDied>) {
    if air.0 <= 0.0 {
        died.write(PlayerDied);
    }
}

// The same cause with a stat of the game: `reached_min` is reported once,
// by the change that emptied the stat.
fn suffocate_on_stat(mut changed: MessageReader<StatChanged>, mut died: MessageWriter<PlayerDied>) {
    for change in changed.read() {
        if change.id.as_str() == "oxygen" && change.reached_min() {
            died.write(PlayerDied);
        }
    }
}

// What the game owns is refilled when the player is back.
fn refill(mut respawns: MessageReader<PlayerRespawned>, mut air: ResMut<Air>) {
    for respawn in respawns.read() {
        air.0 = 100.0;
        info!("died at {}", respawn.died_at);
    }
}

#[derive(Resource)]
struct Air(f32);
```

| To do this | Use |
|---|---|
| Hurt the player | Send `PlayerDamaged { amount }`. `PlayerModifiers::damage_taken` multiplies it. |
| Kill the player | Send `PlayerDied`, or set the health stat to its minimum. |
| Kill or hurt in the frame it happens | Order the system that sends `PlayerDied` or `PlayerDamaged` `.before(PlayerRespawnSystems)`. |
| Know where it died | Read `PlayerRespawned { died_at, respawn_at }`, sent once per respawn, after the move. |
| Move the respawn point | Write `PlayerSpawnPoint` (a bed, a checkpoint). |
| Leave the inventory at the place of death | Add `DeathDropsPlugin<I>`; see [Drops made by the game](#drops-made-by-the-game). |

Several `PlayerDied` messages in one frame are one death. A hard landing in
`PlayerMode::Grounded` sends `PlayerDamaged`; its damage is taken once, by the
same system as any other damage.

### Health and modifiers

The player's health is a stat: the stat `PlayerConfig::health_stat`
(default `"health"`) in the `StatSet` every `Player` entity carries. When the
game registers no stat of that id, `PlayerPlugin` registers
`voxel_framework::player::default_health_stat` (0 to 20, starting full). Damage drains it and reports
`StatChanged`; the maximum is the stat's upper bound.

```rust
use bevy::prelude::*;
use voxel_framework::prelude::*;

// A sturdier player: 40 points. Register it before the first frame.
fn register_health(mut stats: ResMut<StatRegistry>) {
    stats.insert_or_replace(StatDefinition::new("health", 40.0).bounds(0.0, 40.0));
}

// Regeneration is game code: one point per second.
fn regenerate(
    time: Res<Time>,
    stats: Res<StatRegistry>,
    mut players: Query<&mut StatSet, With<Player>>,
) {
    if let Ok(mut values) = players.single_mut() {
        let _ = values.fill("health", time.delta_secs(), &stats);
    }
}
```

The framework never changes the health over time and has no built-in effects.
A game with effects (`EffectRegistry`, `ActiveEffectSet`, or its own) writes
`PlayerModifiers`, which the player and the mining adapter read: `speed`,
`jump` and `gravity` for movement, `mining_speed` for the tool, and
`damage_taken` for incoming damage, all `1.0` by default. `survival_terrain` shows
eight effects built this way.

There is no death screen and no delay: the respawn happens in the frame of
the death, also while a menu is open. A game that wants a pause before the
player is back shows its own screen on `PlayerRespawned`.

### Camera response to movement

`CameraResponseConfig` makes the player camera react to movement: the field of view widens with speed and the camera leans toward sideways movement. The default is neutral (both amounts are zero), so nothing changes until a game sets them:

```rust
app.insert_resource(CameraResponseConfig {
    fov_boost_degrees: 6.0,  // added to the base FOV at full speed; default 0.0
    lean_degrees: 2.0,       // roll toward strafing at full sideways speed; default 0.0
    smoothing_seconds: 0.15, // time constant; default 0.0 follows instantly
    ..default()              // enabled: true, reference_speed: None (= Player::speed)
});
```

Set `enabled` to `false` at runtime (for example from an accessibility setting) to put the camera back to its base field of view and orientation on the next frame while keeping the tuned amounts.

- The boost is added to whatever field of view the camera's `Projection` holds. A value written by something else, such as the settings menu, becomes the new base. `CameraResponse::base_fov_radians()` on the player entity returns the base without the boost.
- The lean is a roll around the view direction. It is removed before `player_look` and applied again after collision, so movement axes, the collision capsule and snap roll use the player's own orientation, and the view direction never changes. Systems that read the player's `Transform` outside the player systems see `up` and `right` tilted by the lean.
- While the pause menu is open the camera is back at its base values.
- With manually registered systems, add `camera_response_restore` before `player_look` and `camera_response_apply` after `player_resolve_collision`.

| Input | Action |
|---|---|
| Mouse | Depends on `PlayerConfig::mode`: `FreeFlightSixDof` gives yaw + pitch with no clamp; `FreeFlightAnchored` gives FPS-style yaw around a world-axis anchor with pitch clamped to ±89° and a level horizon |
| Q / E | In `FreeFlightSixDof`, roll left/right (continuous or snap, configured in the mode); in `FreeFlightAnchored`, switch the anchor to the next signed world axis (±X/±Y/±Z) with a snap animation; disabled in `Grounded` |
| W / S | Forward / backward |
| A / D | Strafe left / right |
| Space | Free flight: move along local up. `Grounded`: jump (not while crouching) |
| Shift | Free flight: move along local down. `Grounded`: sprint (`SPRINT_MULTIPLIER`, 1.6×), only on the ground |
| Ctrl | `Grounded`: crouch at half speed (`PlayerCrouching`); takes priority over sprint |
| Left click in focused window | Lock cursor and enable player input |
| Escape | Without `PauseMenuPlugin`: release cursor (if already free: close focused window). With it: open the pause menu |

These are the default bindings; every key and button in this table except
the mouse movement is an `InputAction` that the game can rebind (see
[Input Bindings](#input-bindings)). The player camera carries
`InteractionCamera`.

The player starts with a free, visible cursor. Click the focused game window to
control it. Losing focus releases control; returning requires another click.
Look and movement ignore input while unfocused or released. Pointer capture does
not grant OS keyboard focus or disable desktop shortcuts. Headless simulations
without a primary window retain synthetic-input support. `PlayerPlugin` runs the
`GameplayInputSystems` set (mining, placement and hotbar input, and any game
system put in it) only while `player_input_active` is true, so those stop with
look and movement; `MiningInputPlugin` then discards half-done mining. Other
input systems can use `player_input_active` as a run condition; keep
`player_look` scheduled so it can discard inactive mouse motion.

For a native diagnostic, run `cargo run --example player_focus`. Click the window,
move with WASD, press Escape, and Alt-Tab away and back. The example logs native
focus events and received keys. Verify that startup and focus return leave the
cursor free, inactive input does not move/rotate the camera, and a fresh focused
click restores control. Check ordinary keys separately from desktop shortcuts.

`PlayerPlugin` works together with `PauseMenuPlugin`: the player pauses with the menu and is brought to rest (no coasting on resume), Escape opens the menu instead of releasing the cursor or closing the window, and click-to-capture and focus-loss release keep working while unpaused.

If your game uses its own `AppState`, gate or order the whole plugin through the `PlayerSystems` set:

```rust
App::new()
    .add_plugins(PlayerPlugin::<DefaultVoxel>::new())
    .configure_sets(Update, PlayerSystems.run_if(in_state(MyState::Playing)));
```

Or skip `PlayerPlugin` and add the systems manually (this drops the plugin's spawn-position persistence):

```rust
use voxel_framework::prelude::{
    player_cursor_system, player_look, player_move, player_resolve_collision,
};

App::new()
    .add_systems(Startup, spawn_player)
    .add_systems(Update, player_cursor_system)
    .add_systems(Update,
        (player_look, player_move::<DefaultVoxel>, player_resolve_collision::<DefaultVoxel>)
            .chain()
            .run_if(in_state(MyState::Playing)),
    );
```

## Mobs

Requires the `mobs` feature (on by default). `MobPlugin<V>` runs the basic mob:
a colored box with patrol/chase/attack AI, gravity and voxel collision.
`spawn_mob` places one by hand.

Mob types are named configurations of that basic mob. Register them in
`MobRegistry` and let `MobSpawnerPlugin<V>` spawn them around every `Player`
according to rules:

```rust
use voxel_framework::prelude::*;

let mut registry = MobRegistry::default();
registry.register("slime", MobConfig::default());
registry
    .register_variant("night_slime", "slime", |config| {
        config.chase_speed = 5.0;
        config.color = Color::srgb(0.3, 0.1, 0.6);
    })
    .unwrap();

let rules = MobSpawnRules::default()
    .with_rule(SpawnRule::new("slime").time(TimeWindow::Day).cap(3))
    .with_rule(
        SpawnRule::new("night_slime")
            .time(TimeWindow::Night)
            .ring(12.0, 32.0)          // min/max distance from the player
            .cap(6)                    // live mobs of this kind per player
            .zone(|ctx| ctx.position.y < 80.0)
            .despawn_outside_window(true),
    );

app.add_plugins(MobPlugin::<MyVoxel>::new())
    .add_plugins(MobSpawnerPlugin::<MyVoxel>::new())
    .add_plugins(WorldClockPlugin) // or DayCyclePlugin, which adds it
    .insert_resource(registry)
    .insert_resource(rules);
```

| Rule field | Default | Meaning |
|---|---|---|
| `weight` | `1.0` | Relative chance among the rules that apply |
| `ring` | `[12, 32]` | Distance band around the player; capped below the kind's `despawn_distance`. Ground rules need at least 1.5 units of width |
| `time` | `Any` | `Any`, `Day` (`[0.25, 0.75)`), `Night`, or `Range { start, end }` (wraps midnight) |
| `placement` | `Ground` | `Ground`: on a solid voxel with two free voxels above, never farther than `ring.max` in 3D. `Air`: free space, for zero-gravity mobs |
| `cap` | `4` | Most live mobs of the kind within `ring.max` of one player |
| `zone` | none | Extra predicate on the candidate position (hook for biomes or regions) |
| `despawn_outside_window` | `false` | Despawn the mob when `time` stops applying |

The spawner evaluates every `MobSpawnRules::interval_secs` (default 2 s) and
spawns at most one mob per player per evaluation, only in loaded chunks.
Time windows read `WorldClock::time_of_day`; without a `WorldClock` (added by
`WorldClockPlugin`, or by `DayCyclePlugin`) only `TimeWindow::Any` rules
apply. No lighting plugin is needed. Mobs despawn by
distance to the nearest `Player`; mob AI still assumes a single `Player`.

## Crosshair

`CrosshairPlugin` (part of `UiPlugin`) draws a center-screen crosshair. By
default it is the four-arm cross described by `CrosshairConfig`. Two more
resources, both initialized by the plugin unless the game inserted them first,
select another shape and switch it with what the player points at:

| Resource | Controls | Default |
|---|---|---|
| `CrosshairConfig` | The classic cross (`color`, `size`, `gap`, `thickness`) and `visible` | white cross, visible |
| `CrosshairStyles` | An optional `CrosshairStyle` for the `idle` state and one for `targeting` | both `None`: the classic cross in every state |
| `CrosshairTarget` | The state: `Idle` or `Targeting` | `Idle` |

A `CrosshairStyle` has a `shape` (`CrosshairShape::Cross`, `Dot`, `Diamond`
outline or `Image(handle)`), a `color`, and `size`, `gap` and `thickness` in
logical pixels. `size` is the arm length of a cross, the diameter of a dot,
the corner-to-corner width of a diamond and the side of an image.

```rust
App::new()
    .insert_resource(CrosshairStyles {
        idle: Some(CrosshairStyle::dot(4.0)),
        targeting: Some(CrosshairStyle {
            color: [1.0, 0.9, 0.3, 1.0],
            ..CrosshairStyle::diamond(18.0)
        }),
    })
    .add_plugins(CrosshairPlugin)
    // Optional: publish the state from a camera raycast.
    .insert_resource(CrosshairReach { max_distance: 6.0 })
    .add_plugins(CrosshairTargetPlugin::<DefaultVoxel>::new());
```

The framework does not decide what "in reach" means; `CrosshairTarget` is
published. `CrosshairTargetPlugin<V>` is an opt-in adapter, not part of
`UiPlugin` or of any bundle: each frame it raycasts along the forward
direction of the `InteractionCamera` (see [Interaction camera](#interaction-camera))
and sets `Targeting` when the first solid
voxel within `CrosshairReach::max_distance` can be mined with the current
`ToolStats::tool_level` (level `0` without that resource), by the mining
level of the block registry (`0` without one). For any other rule,
leave it out and write the resource from a game system:

```rust
fn publish_target(mut target: ResMut<CrosshairTarget>) {
    let can_act = /* the game's own check */ true;
    target.set_if_neq(if can_act {
        CrosshairTarget::Targeting
    } else {
        CrosshairTarget::Idle
    });
}

app.add_systems(Update, publish_target.in_set(CrosshairSystems::Publish));
```

Systems in `CrosshairSystems::Publish` run before the crosshair is redrawn, so
the new state shows in the same frame. Any system can also read
`CrosshairTarget`, for example to show a hint next to the crosshair. A missing
style falls back: `idle: None` keeps the classic cross and `targeting: None`
shows the idle look. Styled shapes are centered on the screen; a state without
a style keeps the classic cross exactly as `CrosshairConfig` draws it.

With `PauseMenuPlugin`, the crosshair is hidden while the pause menu or the
settings screen is open and comes back when the game returns to `Playing`.
The plugin sets the visibility of the crosshair only in the frame the menu
state changes, so a visibility the game sets while playing is kept until the
menu is next opened or closed. Without `PauseMenuPlugin` it never touches it.

## Static Sky

`SkyboxMode::Static` describes a sky with no day cycle: a background color and
any number of layers of unlit figures. The framework decides nothing about the
look; every color, shape, size, count and timing is a value in
`StaticSkyConfig`. The default mode is a plain `SkyboxMode::Color(DEFAULT_SKY_COLOR)`, a light daytime blue; the starfield is opt-in.

```rust
use bevy::prelude::*;
use voxel_framework::prelude::*;

fn sky() -> SkyboxConfig {
    SkyboxConfig {
        mode: SkyboxMode::Static(StaticSkyConfig {
            background: Color::srgb(0.02, 0.02, 0.05),
            seed: 7,
            layers: vec![
                SkyLayer {
                    shape: SkyShape::Quad,
                    count: 600,
                    size: SkyRange::new(1.0, 3.0),
                    colors: vec![(Color::WHITE, 3.0), (Color::srgb(1.0, 0.8, 0.6), 1.0)],
                    placement: SkyPlacement::Scattered,
                    animation: Some(SkyTwinkle {
                        amplitude: 0.4,
                        period: SkyRange::new(4.0, 9.0),
                        groups: 8,
                    }),
                    ..default()
                },
                SkyLayer {
                    shape: SkyShape::Diamond,
                    count: 12,
                    size: SkyRange::fixed(20.0),
                    region: SkyRegion::band(0.2, 0.6),
                    ..default()
                },
            ],
            ..default()
        }),
    }
}
```

Insert the resource before adding `SkyboxPlugin` (or `VoxelPlugin`, which
includes it).

| `SkyLayer` field | Default | Meaning |
|---|---|---|
| `shape` | `SkyShape::Cube` | `Cube`, `Quad`, `Diamond` (octahedron) or `Mesh(handle)`; meshes are unit-sized and scaled by the figure size |
| `count` | `0` | Number of figures |
| `size` | `1.0` | A value or a `SkyRange`, picked per figure |
| `colors` | empty (white) | `(Color, weight)` pairs, picked per figure |
| `placement` | `SkyPlacement::Even` | `Even` golden-angle spiral or seeded `Scattered` |
| `region` | full sphere | `SkyRegion::full()`, `band(min, max)` or `cap(center, half_angle)`, in radians |
| `orientation` | `SkyOrientation::FaceCenter` | `FaceCenter` turns local `+Z` to the sky center; `WorldAligned` keeps the world axes |
| `animation` | `None` | `SkyTwinkle`: brightness varies between `1 - amplitude` and `1` |

`StaticSkyConfig` also has `radius` (default `900.0`, keep it below the camera
far plane), `seed`, and `follow_viewer` (default `true`), which keeps the sky
centered on `ViewerPosition` so figures stay at a fixed distance.
`StaticSkyConfig::from_starfield(&StarfieldConfig::default())` gives the
starfield as a one-layer static sky to extend.

The layout comes from pure functions, `skybox::generate_sky_layer` and
`skybox::generate_sky_layout`, so the same configuration always gives the same sky and
a game can inspect or test it without a window. Animated layers use one
material per color and group, not per figure. The sky is built once at
startup, `world.toml` cannot describe it, and `DayCyclePlugin` overrides the
background color when both are active.

## Ambient Particles

`AmbientParticlesPlugin` (Default Implementation, not part of any bundle)
keeps a pool of small unlit particles in a sphere around `ViewerPosition`.
They have no gravity and no lifetime: each one rests at a fixed place in the
world, so the field streams past when the viewer moves. A particle that leaves
the volume is recycled on the opposite side, and particles shrink to nothing
near the surface of the sphere so recycling does not pop.

```rust
use bevy::prelude::*;
use voxel_framework::prelude::*;

App::new()
    .add_plugins(DefaultPlugins)
    .insert_resource(AmbientParticlesConfig {
        count: 200,
        volume_radius: 30.0,
        size_range: (0.02, 0.06),
        color: Color::srgb(0.8, 0.85, 1.0),
        shape: AmbientParticleShape::Sphere,
        ..Default::default()
    })
    .add_plugins(AmbientParticlesPlugin)
    .run();
```

| Field | Meaning | Default |
|---|---|---|
| `enabled` | Show particles; `false` empties the pool | `true` |
| `count` | Pooled entities, spread over the cube that bounds the volume (a little over half are inside the sphere at once) | `96` |
| `volume_radius` | Radius of the visible sphere around the viewer | `24.0` |
| `size_range` | Smallest and largest particle size | `(0.03, 0.08)` |
| `color` | Base color of the shared unlit material; alpha below 1 blends | white |
| `shape` | `Cube`, `Sphere` or `Custom(Handle<Mesh>)` (unit-size mesh) | `Cube` |
| `edge_fade` | Fraction of the radius over which particles shrink at the edge | `0.25` |
| `drift_speed` | Speed of each particle along its own fixed direction | `0.0` |
| `seed` | Seed of the particle field | `0` |

All particles share one mesh and one material (`AmbientParticleAssets`); sizes
are applied through each entity's `Transform`. The config can be changed at
runtime. The systems run in `PostUpdate` in the `AmbientParticleSystems` set,
so a `ViewerPosition` written in `Update` is used in the same frame. The game
must keep `ViewerPosition` updated; the framework never discovers a camera.

Placement is a pure function, `particles::ambient_particle_state(index, viewer,
elapsed_secs, &config)`, which a game can call to test or preview a
configuration without a window.

## Pickup Notifications

With `items`, `PickupNotificationPlugin<I>` (no bundle adds it: add it for
your item type) shows a timed `+N ItemName` line for each `ItemPickedUp<I>`
message. Four resources configure it; the plugin initializes each one unless
the game inserted it first, and the defaults give a plain white line per
pickup in the top-right corner.

| Resource | Controls | Default |
|---|---|---|
| `PickupNotificationConfig` | Visibility, duration, text color, how many at once | visible, 3 s, white, 5 |
| `PickupNotificationFilter` | Which pickups notify: `Every`, `FirstPerItemType`, `OnRequest` | `Every` |
| `PickupNotificationLayout` | `anchor` (a `HudAnchor`), `offset`, optional `background`, `padding`, `accent_bar` and `label` line | top-right, `[16, 16]`, no decoration |
| `PickupNotificationSeen<I>` | Item types already announced under `FirstPerItemType` | empty |

```rust
App::new()
    .insert_resource(PickupNotificationFilter::FirstPerItemType)
    .insert_resource(PickupNotificationLayout {
        anchor: HudAnchor::BottomLeft,
        offset: [24.0, 96.0],
        background: Some([0.0, 0.0, 0.0, 0.6]),
        padding: [10.0, 6.0],
        accent_bar: Some(PickupNotificationAccentBar {
            color: [1.0, 0.8, 0.2, 1.0],
            width: 4.0,
        }),
        label: Some(PickupNotificationLabel {
            text: "New item".to_string(),
            color: [1.0, 0.8, 0.2, 1.0],
        }),
    })
    .add_plugins(PickupNotificationPlugin::<DefaultItem>::new());
```

`PickupNotificationSeen<I>` lives in memory only. To keep "first time" across
sessions, save the items yourself and call `insert` for each on load; `clear`
starts over.

For a rule of your own, set `PickupNotificationFilter::OnRequest`, read
`ItemPickedUp<I>` in a game system and write `ShowPickupNotification<I>` for
the pickups to announce. That message is shown under every filter and does not
touch the seen record.

Placement follows `PickupNotificationLayout` whenever it changes; decoration
applies to notifications spawned afterwards. Both text lines use the same
font (`UiFonts::text`, see [UI Fonts](#ui-fonts)) and size.

## Text Shadow

Text drawn straight over the scene is hard to read over bright terrain.
Insert `UiTextShadow` and the text of the retained HUD, of the hotbar and of
the pickup notifications gets a shadow. No plugin inserts it, so without it
nothing changes.

```rust
use bevy::prelude::*;
use voxel_framework::prelude::*;

App::new()
    .add_plugins(VoxelHudPlugin)
    .insert_resource(UiTextShadow {
        offset: Vec2::new(1.0, 1.0),               // logical pixels; y is down
        color: Color::srgba(0.0, 0.0, 0.0, 0.75),
    });
```

Those are also the values of `UiTextShadow::default()`. The resource can be
inserted, changed or removed at any time and the text follows in the same
frame. Give text of the game the same shadow with the `ShadowedText` marker:

```rust
use bevy::prelude::*;
use voxel_framework::prelude::*;

fn spawn_label(mut commands: Commands) {
    commands.spawn((Text::new("Sector 7"), ShadowedText));
}
```

The shadow is one copy of the glyphs behind the text; Bevy has no outline for
UI text. Menus and the loading screen are not shadowed: their text sits on a
background. The system that applies the shadow comes with `VoxelHudPlugin`,
`HotbarContentPlugin` and `PickupNotificationPlugin`; marked text in an app
with none of them gets no shadow.

## UI Fonts

The `UiFonts` resource holds the fonts of the text drawn by the built-in UI
plugins. Its default is two default handles, which select the engine default
font, so nothing changes until a game inserts its own:

```rust
use voxel_framework::prelude::UiFonts;

fn load_fonts(mut commands: Commands, asset_server: Res<AssetServer>) {
    commands.insert_resource(UiFonts::new(
        asset_server.load("fonts/Display.ttf"),
        asset_server.load("fonts/Text.ttf"),
    ));
}

app.add_systems(Startup, load_fonts);
```

| `UiFonts` field | Used by |
|---|---|
| `display` | Loading screen title (`LoadingScreenPlugin`), titles of the pause menu and the settings screen (`PauseMenuPlugin`) |
| `text` | Retained HUD text (`VoxelHudPlugin`), hotbar item name, symbols and counts (`HotbarContentPlugin<I>`), pickup notification lines (`PickupNotificationPlugin<I>`), buttons, labels and values of the pause menu and the settings screen (`PauseMenuPlugin`) |

`UiFonts::uniform(font)` uses one font for both. The struct is
`#[non_exhaustive]`, so build it with `new` or `uniform`, or change the fields
of `UiFonts::default()`.

A change to the resource at runtime is applied to the text that is already on
screen, not only to text spawned later. The system that inserts it therefore
needs no ordering against the plugins, and fonts can be swapped while the game
runs.

One retained HUD element can use another font, which takes precedence over
`UiFonts::text`:

<!-- snippet-params: mut registry: ResMut<HudRegistry>, asset_server: Res<AssetServer> -->
```rust
registry.register(
    HudElementDefinition::new("title", HudPresentation::Text(HudText::new("title_value")))
        .font(asset_server.load("fonts/Display.ttf")),
)?;
```

The framework only stores the handles: the game loads the fonts. The debug
overlay always uses the engine default font.

### Bold, light and other weights

Each text of the built-in plugins is drawn with the face of its file, whatever
the weight of that file: a bold-only family such as `DejaVuSerif-Bold.ttf`
works as a `display` font. The framework reads the weight class of the file
once it is loaded and sets `TextFont::weight` to it.

This matters because Bevy 0.18 asks the text engine for the family of the
file at the weight of `TextFont::weight`, which is 400 unless it is set, and
the engine takes a face of that family only at exactly that weight. For text
of your own with a font whose weight is not 400, set the weight of the file,
or the text may be drawn in another font that is already loaded:

<!-- snippet-params: asset_server: Res<AssetServer> -->
```rust
commands.spawn((
    Text::new("Title"),
    TextFont {
        font: asset_server.load("fonts/DejaVuSerif-Bold.ttf"),
        weight: FontWeight::BOLD,
        ..default()
    },
));
```

The pause menu and the settings screen follow `UiFonts` too, so the two faces
are configured once: the titles (`PAUSED`, `SETTINGS`) use `display` and the
buttons, labels and values use `text`. Two things differ from the other
plugins, because the menus fall back to an embedded font and have a font
setting of their own:

- A field left at its default handle is not used. Without a `display` font the
  titles use the font of the menu text; without a `text` font the menus keep
  `PauseMenuConfig::font`.
- A `PauseMenuConfig::font` the game set itself stays the font of the menu
  text, whatever `UiFonts::text` is. The titles still use `display`.

The menus read `UiFonts` when they open; a change shows the next time a menu
is shown. The arrows of the settings screen always use
`PauseMenuConfig::symbol_font`.

## Headless Tests

`HeadlessPlugins` replaces `DefaultPlugins` in an integration test, a smoke run or a tool, so the game's own composition of framework plugins builds and updates with no window, GPU or audio device. Keep the composition in one function and call it from the desktop `main` and from the tests:

```rust
use bevy::prelude::*;
use voxel_framework::prelude::*;

fn game(app: &mut App) {
    app.add_plugins(VoxelPlugin::<DefaultVoxel>::new())
        .add_plugins(GeneratorPlugin::<DefaultVoxel>::new())
        .add_plugins(PlayerPlugin::<DefaultVoxel>::new());
}

#[test]
fn the_game_runs_headless() {
    let mut app = App::new();
    app.add_plugins(HeadlessPlugins::default()); // instead of DefaultPlugins
    game(&mut app);
    app.update();
}
```

The group adds Bevy's task pools (terrain generation runs on the async compute pool, as on the desktop), time, frame count, assets, states, and keyboard and mouse input with the `MouseMotion` and `MouseWheel` messages, plus empty storage for `Mesh`, `Image` and `StandardMaterial`, `Font` with the `ui` feature and `AudioSource` with `audio`. Nothing is drawn, played or decoded. Drive input as the window would: write `KeyboardInput` / `MouseButtonInput` messages, which `InputPlugin` turns into `ButtonInput` in `PreUpdate`, or press and release `ButtonInput` directly between updates.

`HeadlessPlugins::without_generation()` adds `GenerationOffPlugin`, which keeps `GeneratorSystems` from running: requested chunks are neither generated nor restored from disk, and chunks the test spawns and registers in `ChunkManager` stay as they are. The generator plugins stay in the app, so the composition is the same.

The group does not move saved data: `PlayerPlugin`, `PersistencePlugin` and `SettingsPlugin` still write in the directory chosen by `WorldStorage` (`worlds/world/` by default). In tests, insert `WorldStorage::new(temp_dir.path(), "test")`, or `WorldStorage::disabled()` to write nothing. The framework's `tests/it/headless.rs` runs a composition close to the `survival_terrain` example this way.

## Test Automation

With the `automation` cargo feature, `AutomationPlugin` lets a script or a remote client drive a running game: press keys, mouse buttons and UI buttons, turn the mouse wheel, move the camera, list the UI on screen, save screenshots, and exit with a status code. It exists so a change to something drawn can be checked without a person watching the window.

It is off by default twice over: nothing is compiled without the feature, and with the feature the plugin still does nothing unless the game adds `AutomationPlugin::enabled(config)`, typically behind a command-line flag of its own. The framework never enables it by itself, and the remote endpoint only ever listens on `127.0.0.1`.

```sh
cargo run --example basic_world --features asteroid,automation -- \
    --automation examples/automation/pause_menu.json
```

That run opens the pause menu and its settings submenu, saves three screenshots and a UI listing under `./automation/`, and exits. The script format, the remote methods and the limits are in [`docs/automation.md`](docs/automation.md).

Scripts find UI elements by an `AutomationId`, which is always compiled and does nothing by itself. The framework's own screens carry stable ids (`pause.resume`, `settings.fov.increase`, `settings.custom.<key>.value`, `hotbar.slot.0`, `loading.screen`, …), listed in [`docs/automation.md`](docs/automation.md#names-of-the-built-in-ui); tag your own UI the same way so scripts do not depend on visible text.

## Pause Menu

`PauseMenuPlugin` is an optional plugin that provides a full pause menu with a settings submenu. It pauses the game through the engine state `PauseState` (module `pause`, registered by `PausePlugin`, which the menu adds), and keeps its own screens in the sub-state `PauseMenuState`, which exists only while paused. `PlayerPlugin`, the camera response and the crosshair read `PauseState` automatically; gate your own gameplay systems on it:

```rust
use voxel_framework::prelude::{PauseMenuPlugin, PauseState};

App::new()
    .add_plugins(VoxelPlugin::<DefaultVoxel>::new())
    .add_plugins(PauseMenuPlugin)
    .add_plugins(PlayerPlugin::<DefaultVoxel>::new())
    .add_systems(Update, my_gameplay_system.run_if(in_state(PauseState::Playing)));
```

The built-in input adapters stop with the pause too. `MiningInputPlugin`, `PlacementInputPlugin` and `HotbarPlugin` run their systems in the `GameplayInputSystems` set, and `PausePlugin` runs that set only while `PauseState` is `Playing`: clicks, the wheel and the number keys used in a menu do not mine, place or change the hotbar. When the state returns to `Playing`, every mouse button is released, so the press on Resume does not keep mining. Put your own gameplay input systems in the same set (`.in_set(GameplayInputSystems)`) to get the same behavior.

A game with its own pause or inventory screen adds `PausePlugin` (with or without the menu) and sets `NextState<PauseState>` itself: the player, the input adapters and the crosshair pause with it. While `PauseState` exists, `player_cursor_system` leaves Escape to the owner of the pause.

A UI of its own that owns input can also configure the set directly: `app.configure_sets(Update, GameplayInputSystems.run_if(my_condition))`. All conditions on the set apply together; `PlayerPlugin` adds one for window focus and cursor capture. In every frame where the set does not run, `MiningInputPlugin` discards half-done mining, so the crack does not stay on screen and the next press starts from zero.

Cursor ownership with both plugins:

| Event | Result |
|---|---|
| Left click in the focused window while playing | Cursor captured |
| Window loses focus | Cursor released; the game does not pause |
| Escape while playing | Menu opens, cursor released (the window never closes) |
| Resume or Escape in the menu | Cursor captured again if the window is focused |
| Click on a menu button other than Resume | Does not capture the cursor |

If you register the player systems by hand instead of using `PlayerPlugin`, add `player_cursor_system` too: the pause menu on its own does not capture on the first click or release on focus loss.

| State | Description |
|---|---|
| `PauseState::Playing` | Normal gameplay — menus hidden, no `PauseMenuState` |
| `PauseState::Paused` + `PauseMenuState::Main` | Pause overlay visible (Resume / Settings / Quit) |
| `PauseState::Paused` + `PauseMenuState::Settings` | Settings submenu: FOV, SFX volume, render distance, mouse sensitivity and the options the game registered |

The Settings submenu edits four values: field of view (the camera's `Projection` and `PlayerConfig::fov_degrees`), SFX volume (`SfxConfig::volume`), render distance (`WorldConfig` and `ChunkManager`) and mouse sensitivity (`PlayerConfig::sensitivity` and every live `Player`). Leaving it writes `SaveSettingsRequest` (module `settings`).

### Saving the settings

`SettingsPlugin` keeps those four values for one world. It is opt-in and no bundle adds it:

```rust
App::new()
    .add_plugins(PauseMenuPlugin)
    .add_plugins(SettingsPlugin)
    .insert_resource(WorldStorage::new("worlds", "my_world"));
```

- **At startup** it reads `worlds/my_world/settings.json` (`WorldStorage::settings_file()`) and writes the values to `PlayerConfig`, `WorldConfig`, `ChunkManager` and `SfxConfig`, each only if the resource exists. It runs in `SettingsSystems::Load`, after `world.toml` is loaded and before `spawn_player`, so the player spawns with the saved field of view and sensitivity.
- **On `SaveSettingsRequest`** it writes the current values to the file. Any system may write that message.
- A missing or unreadable file changes nothing. Values outside the menu ranges are limited to them (50–120°, 0–1, 4–32 chunks, 10–100 %).
- The render distance is the load distance rounded to whole chunks. The settings screen shows that value and the file stores the same one, odd counts included: the default 150 world units are 9 chunks. The arrows move to the next even count up or down (9 → 10 or 8, then by two). Nothing is snapped while the player does not press them.
- A saved render distance equal to the configured load distance, in whole chunks, leaves both distances as they are: a `world.toml` with 150 world units and a saved `9` keep 150 and your unload distance. A different one sets the load distance to that many chunks and the unload distance to the load distance plus `RENDER_DISTANCE_UNLOAD_MARGIN` (32 world units), which is what the menu does.
- The file follows `WorldStorage` (see "Where a world is stored"). With `WorldStorage::disabled()` nothing is read or written.

For different rules, skip the plugin and use `PersistedSettings::load_from`, `apply`, `capture` and `save_to` from your own systems; `save_to` returns the write error, if any.

### Options defined by the game

A game can add its own options to the settings screen. The framework shows them after the built-in ones with the same theme, keeps their values and saves them; what an option does is up to the game.

```rust
fn apply_chamfer(
    mut changed: MessageReader<SettingChanged>,
    settings: Res<CustomSettings>,
    mut mesh: ResMut<MeshConfig>,
) {
    if changed.read().any(|change| change.key == "edge_chamfer") {
        let on = settings.bool("edge_chamfer").unwrap_or(true);
        mesh.edge_chamfer = on.then_some(0.1);
    }
}

App::new()
    .add_plugins(PauseMenuPlugin)
    .add_plugins(SettingsPlugin)
    .register_setting(SettingDef::toggle("edge_chamfer", "Edge chamfer", true))
    .register_setting(SettingDef::stepper("ui_scale", "UI scale", 0.5, 2.0, 0.25, 1.0))
    .add_systems(Update, apply_chamfer);
```

- `SettingDef::toggle(key, label, default)` is on or off. `SettingDef::stepper(key, label, min, max, step, default)` is a number changed in fixed steps between two limits.
- `CustomSettings` holds the current values: `bool(key)`, `number(key)`, `value(key)`, `set(key, value)`.
- `SettingChanged { key }` is written when the player presses a control, and at startup for each option whose saved value is not the one it had. The framework writes nothing to `MeshConfig` or any other resource for these options.
- With `SettingsPlugin` the values are saved in the same `settings.json`, under `custom`. A saved value that is missing, of the wrong kind or outside the limits falls back to the default or the nearest limit. A saved key that is no longer registered is dropped at the next save.
- Each option's default is the one the game registers. A game that registers nothing sees no change in the menu or in the file.

The panel grows by one row per option; the menu does not scroll, so keep the list short. Each label stays on one line: a label longer than the built-in ones widens the label column, and the panel with it when `PauseMenuTheme::panel_width` is `Auto`. With a fixed `panel_width` the row does not shrink, so a label too long for it overflows the panel.

### Outlined buttons

`PauseMenuButtonOutlines` gives the buttons a border, one color per
interaction state. `button` is for the primary buttons (`Resume`, `Back`) and
`secondary_button` for every other one, the same split as `PauseMenuTheme`.
The border is drawn inside the size the button already has and follows
`corner_radius`.

```rust
use bevy::prelude::*;
use voxel_framework::prelude::*;

let ink = Color::srgb(0.12, 0.10, 0.08);
App::new()
    .add_plugins(DefaultPlugins)
    .insert_resource(PauseMenuTheme {
        // No fill: the secondary buttons are only an outline.
        secondary_button: ButtonColors {
            normal: Color::NONE,
            hovered: ink.with_alpha(0.08),
            pressed: ink.with_alpha(0.16),
            text: ink,
        },
        ..default()
    })
    .insert_resource(PauseMenuButtonOutlines {
        secondary_button: Some(ButtonOutline::solid(2.0, ink)),
        ..default()
    })
    .add_plugins(PauseMenuPlugin);
```

`ButtonOutline { width, normal, hovered, pressed }` sets a color per state;
`ButtonOutline::solid(width, color)` uses one color for the three. Both
outlines default to `None`, which is the button without a border. The
resource is read when a menu is opened.

### Customizing the font

A game that inserts [`UiFonts`](#ui-fonts) needs nothing here: the menus use
its `display` face for the titles and its `text` face for everything else.

To give the menus a text face of their own, override `PauseMenuConfig` before
adding the plugin. It takes precedence over `UiFonts::text` in the menus; the
titles keep following `UiFonts::display`:

```rust
use bevy::prelude::*;
use voxel_framework::prelude::PauseMenuConfig;

fn setup(mut commands: Commands, asset_server: Res<AssetServer>) {
    commands.insert_resource(PauseMenuConfig {
        font: asset_server.load("fonts/MyFont.ttf"),
        // The arrows of the settings screen keep the built-in symbol font.
        ..default()
    });
}
```

### Customizing colors and the panel

The menu is a full-screen overlay that dims the scene and a centered panel that holds the title and the controls. Insert a `PauseMenuTheme` resource to restyle both the pause menu and its settings submenu; anything you leave out keeps the built-in look:

```rust
use voxel_framework::prelude::{ButtonColors, PauseMenuTheme};

app.insert_resource(PauseMenuTheme {
    overlay: Color::srgba(0.0, 0.0, 0.0, 0.5),
    panel: Color::srgb(0.95, 0.95, 0.92),
    header: Color::srgb(0.1, 0.1, 0.1),
    button: ButtonColors {
        normal: Color::srgb(0.2, 0.2, 0.2),
        hovered: Color::srgb(0.3, 0.3, 0.3),
        pressed: Color::srgb(0.1, 0.1, 0.1),
        text: Color::WHITE,
    },
    corner_radius: 8.0,
    panel_width: Val::Px(520.0),
    panel_padding: UiRect::all(Val::Px(32.0)),
    ..Default::default()
});
```

| Field | Default | Applies to |
|---|---|---|
| `overlay` | `Color::srgba(0.0, 0.0, 0.0, 0.78)` | Full-screen dim behind the panel |
| `panel` | `Color::NONE` | Background of the centered panel |
| `header` | `Color::WHITE` | Menu title (`PAUSED`, `SETTINGS`) |
| `text` | `Color::WHITE` | Current value in each settings row |
| `label` | `Color::srgb(0.8, 0.8, 0.8)` | Name of each settings row |
| `button` | dark blue-grey, white text | `Resume` and `Back` |
| `secondary_button` | same as `button` | `Settings`, `Quit` and the settings arrows |
| `corner_radius` | `0.0` | Panel and buttons, in logical pixels |
| `panel_width` | `Val::Auto` | Panel width; `Auto` fits the content |
| `panel_padding` | `UiRect::ZERO` | Space between the panel's edges and its content |

`ButtonColors` holds the `normal`, `hovered` and `pressed` backgrounds and the label's `text` color. The theme is read when a menu opens and when a button changes interaction state, so a change made while a menu is open is fully visible the next time it opens. Button sizes, font sizes and the order of the controls are fixed.

## Sound Effects

Sound effects are split into a request layer and a playback layer. `SfxPlugin` (included in `VoxelPlugin`) turns framework events into `SfxRequest` messages; `DefaultAudioPlugin` (opt-in, feature `audio`) plays them with Bevy audio, or you read the messages in your own playback system. `SfxConfig` maps each `SfxEvent` to asset paths and holds the SFX volume; it is an ordinary resource, so paths can be re-registered at runtime to swap a sound set.

The framework requests every `SfxEvent` except `Custom`; the game only registers files:

| Event | Requested by | When |
|---|---|---|
| `Mining` | `SfxPlugin`, from `MiningProgress` | When a voxel starts being mined, then every `SfxConfig::mining_interval` seconds (default `0.25`); not on the frame it breaks |
| `MiningComplete` | `SfxPlugin`, from `VoxelBroken` | A voxel is broken |
| `BlockPlace` | `SfxPlugin`, from `VoxelPlaced` | A voxel is placed |
| `ItemPickup` | `DropsPlugin`, next to `ItemPickedUp` | A drop is collected (not when the container is full) |
| `HotbarScroll` | `SfxPlugin`, from `HotbarSelectionChanged` (`items`) | The selected slot changes, by wheel or number key |
| `PauseOpen`, `PauseClose` | `PauseMenuPlugin` | The pause menu opens or closes |
| `Footstep(byte)` | `PlayerPlugin` | Each step on solid ground |

`Mining`, `MiningComplete`, `BlockPlace`, `ItemPickup` and `Footstep` carry the world position. A `mining_interval` that is NaN, infinite, zero or negative keeps only the first `Mining` request of each voxel.

```rust
use voxel_framework::prelude::*;

fn setup_audio(mut sfx: ResMut<SfxConfig>) {
    sfx.register(SfxEvent::ItemPickup, vec!["sounds/pickup.ogg"]);
    sfx.register(SfxEvent::Custom("alarm".into()), vec!["sounds/alarm.ogg"]);
}

App::new()
    .add_plugins(DefaultPlugins)
    .add_plugins(VoxelPlugin::<DefaultVoxel>::new()) // includes SfxPlugin
    .add_plugins(DefaultAudioPlugin)
    .add_systems(Startup, setup_audio);
```

### Pitch per request

`PitchedSfxRequest` is a second message with the same event and optional position as `SfxRequest`, plus a playback-speed multiplier. `SfxRequest` itself is unchanged.

```rust
fn rising_sound(mut streak: Local<u32>, mut sfx: MessageWriter<PitchedSfxRequest>) {
    let pitch = 1.0 + 0.05 * (*streak).min(12) as f32;
    *streak += 1;
    sfx.write(PitchedSfxRequest::new(SfxEvent::ItemPickup, pitch));
    // With a position: PitchedSfxRequest::new(event, pitch).at(world_pos)
}
```

Pitch is playback speed: `2.0` is one octave up and half as long. NaN, infinite, zero and negative values play at normal speed; other values are clamped to `0.1..=8.0`. A custom playback system that wants pitched sounds reads `PitchedSfxRequest` and uses `effective_pitch()`.

### Muffling sound effects

`SfxFilter` is a resource, initialized by `DefaultAudioPlugin` with the filter off. Set a cutoff to low-pass filter the sound effects that plugin plays, and clear it to return to normal:

```rust
fn enter_muffled_state(mut filter: ResMut<SfxFilter>) {
    filter.low_pass_hz = Some(700.0);
}

fn leave_muffled_state(mut filter: ResMut<SfxFilter>) {
    *filter = SfxFilter::NONE;
}
```

Limits:

- Only sounds played by `DefaultAudioPlugin` are filtered. Audio you spawn yourself, and custom playback systems, are not.
- The filter is chosen when a sound starts. A sound started while the filter is on follows later cutoff changes; a sound started while it is off stays unfiltered until it ends.
- It is a 12 dB/octave low-pass per channel. There are no other effects.
- NaN, infinite, zero and negative cutoffs mean "no filter"; other values are clamped to `20..=20000` Hz.
- It needs Bevy's `AudioPlugin` and `AssetPlugin` (both in `DefaultPlugins`).

## Lighting

Three optional Default Implementation plugins in `lighting`. No bundle adds them, and each one does nothing until the game configures it. Every color, intensity, angle and budget comes from the game.

```rust
use bevy::prelude::*;
use voxel_framework::prelude::*;

fn setup(mut commands: Commands, mut lights: ResMut<PlacedLights>) {
    // The game decides which entity carries the headlamp.
    commands.spawn((Camera3d::default(), Headlamp { enabled: false, range: 30.0, ..default() }));
    // A light recorded at a voxel position.
    lights.insert(placed_light_voxel(Vec3::new(4.2, 10.9, -2.5)), PlacedLight::default());
}

fn toggle_headlamp(keys: Res<ButtonInput<KeyCode>>, mut lamps: Query<&mut Headlamp>) {
    if keys.just_pressed(KeyCode::KeyF) {
        for mut lamp in &mut lamps {
            lamp.toggle();
        }
    }
}

App::new()
    .add_plugins(DefaultPlugins)
    .add_plugins(VoxelPlugin::<DefaultVoxel>::new())
    .insert_resource(SceneLightingConfig {
        sun: Some(SunConfig { direction: Vec3::new(-1.0, -2.0, -1.0), shadows_enabled: true, ..default() }),
        fill: Some(FillLightConfig { color: Color::srgb(0.5, 0.6, 1.0), illuminance: 300.0, direction: None }),
        ambient: None,
    })
    .insert_resource(PlacedLightBudget { max_active: 8, max_distance: 96.0 })
    .add_plugins((SceneLightingPlugin, HeadlampPlugin, PlacedLightsPlugin))
    .add_systems(Startup, setup)
    .add_systems(Update, toggle_headlamp.before(LightingSystems::Headlamp))
    .run();
```

### Fixed sun, fill light and ambient

`SceneLightingPlugin` keeps the scene equal to the `SceneLightingConfig` resource and applies changes made at runtime. The default config is all `None`, which creates nothing.

| Field | Type | Effect |
|---|---|---|
| `sun` | `Option<SunConfig>` | A directional light tagged `SceneSunLight`: `color`, `illuminance`, `direction` (the way the light travels), `shadows_enabled` |
| `fill` | `Option<FillLightConfig>` | A shadowless directional light tagged `SceneFillLight`: `color`, `illuminance`, optional `direction`. Without a direction it opposes the sun |
| `ambient` | `Option<AmbientConfig>` | `color` and `brightness` written to Bevy's `GlobalAmbientLight`. `None` leaves it untouched |

`DayCyclePlugin` animates its own sun (`SunLight`) and the ambient brightness from `WorldClock`; set the starting time and the length of a day in `WorldClock` and the light in `DayCycleConfig`. The two plugins use different markers and do not edit each other's lights; pick one for the sun. To add a fill light to a day cycle, set only `fill`, with an explicit `direction`.

### Headlamp

`HeadlampPlugin` gives every entity that has a `Headlamp` component a child spot light (tagged `HeadlampLight`) that shines along the carrier's local `-Z`, which is where a camera looks. The framework does not look for a player or a camera: the game adds the component to the entity it wants, which needs a `Transform` and a `Visibility`. The fields are `enabled`, `color`, `intensity`, `range`, `radius`, `inner_angle`, `outer_angle`, `shadows_enabled` and `offset`; the default equals Bevy's `SpotLight::default()`, switched on. Changing a field updates the light, `Headlamp::toggle()` flips `enabled`, and removing the component despawns the light. The plugin reads no input.

### Placed lights

`PlacedLights` is a resource that records lights by voxel position (`insert`, `remove`, `get`, `get_mut`, `contains`, `iter`, `len`, `clear`). `PlacedLightsPlugin` shows a record as a point light (tagged `PlacedLightSource`) only while it is active, which means: its chunk is loaded, it is within `PlacedLightBudget::max_distance` of the `ViewerPosition`, and it is among the `max_active` nearest such lights (default `16`, no distance limit).

When a chunk unloads, the lights in it are despawned and their records stay, so they come back when the chunk loads again. The framework does not tie a record to the voxel at its position and does not save the records: remove the record when the game breaks the voxel that holds the light, and store the records with the game's own save data.

## Coordinate Utilities

Four free functions convert between world space, chunk grid, and local voxel space. All are available via `use voxel_framework::prelude::*`.

```rust
use bevy::math::Vec3;
use voxel_framework::prelude::*;

let world_pos = Vec3::new(18.5, 0.0, 0.0);

// Which chunk contains this world position?
let coord = world_to_chunk_coord(world_pos);
// → IVec3(1, 0, 0)  (chunk boundary at x=16.0)

// Which voxel within that chunk?
let (lx, ly, lz) = world_to_local_coord(world_pos);
// → (2, 0, 0)

// World-space minimum corner of a chunk.
let origin = chunk_origin(coord);
// → Vec3(16.0, 0.0, 0.0)

// World-space center of a chunk.
let center = chunk_center(coord);
// → Vec3(24.0, 8.0, 8.0)
```

All functions use Euclidean division so negative coordinates map to the correct chunk (e.g. `world_pos.x = -1.0` maps to chunk `-1`, not `0`).

## Asteroid Materials and Classes

The asteroid generator is behind the Cargo feature `asteroid` (off by default) and is not in the prelude: import it from `voxel_framework::generator::asteroid`. `AsteroidGenerator` is generic over the voxel palette. `AsteroidGenerator::new(config)` builds the field of its own `AsteroidVoxel` palette (rock with rare mineral, silicon crystal and iron ore veins) and its output for a given configuration does not change. `AsteroidGenerator::with_materials(config, materials)` takes your own material set for any `V: VoxelType`:

<!-- snippet-features: asteroid -->
```rust
use std::sync::Arc;
use voxel_framework::generator::asteroid::{
    AsteroidClass, AsteroidConfig, AsteroidGenerator, AsteroidMaterials, AsteroidMineral,
    MineralPlacement,
};
use voxel_framework::prelude::*;

let materials = AsteroidMaterials::new(vec![
    // Common kind: stone with a metal core.
    AsteroidClass::new(MyVoxel::Stone)
        .with_weight(3.0)
        .with_mineral(
            AsteroidMineral::new(MyVoxel::Metal, 0.10, 100)
                .with_placement(MineralPlacement::RadialBand { min: 0.0, max: 0.5 }),
        ),
    // Rarer kind: small asteroids made of ice with scattered crystals.
    AsteroidClass::new(MyVoxel::Ice)
        .with_mineral(AsteroidMineral::new(MyVoxel::Crystal, 0.35, 200))
        .with_radius_range(10.0, 20.0),
])
.with_origin_class(0);

let generator = AsteroidGenerator::with_materials(AsteroidConfig::default(), materials);

app.add_plugins(GeneratorPlugin::<MyVoxel>::new())
   .insert_resource(GeneratorResource::<MyVoxel> {
       generator: Arc::new(generator),
   });
```

- **`AsteroidClass<V>`** is a kind of asteroid: `weight` (relative likelihood), `base` (the voxel used where no mineral matches), `minerals` and an optional `radius_range`. Each asteroid gets one class, chosen from the seed, so the same configuration and materials always give the same field.
- **`AsteroidMineral<V>`** is one rule: `voxel`, `threshold`, `seed_offset`, `noise_frequency` and `placement`. Each rule samples its own noise field in `[-1, 1]` and claims the voxel where the sample exceeds `threshold`, so a higher threshold is a rarer mineral. Rules are tried in order and the first match wins. Give each rule of a class a different `seed_offset`.
- **`MineralPlacement`** limits a rule by depth: `Anywhere`, or `RadialBand { min, max }` in fractions of the asteroid radius (`0.0` center, `1.0` nominal surface).
- **`AsteroidMaterials::origin_class`** forces the class of the asteroid at the world origin, for a spawn asteroid of a known kind. `AsteroidGenerator::asteroid_class(index)` reports the class assigned to each asteroid.

Asteroid positions depend only on `AsteroidConfig`; a class's `radius_range` changes sizes, not positions. `AsteroidConfigToml::from_file("world.toml")?.to_config()` gives the `AsteroidConfig` built from the `[asteroids]` section for use with `with_materials`. The material set is owned data inside the generator, so it follows the generator rule: nothing is read from the Bevy `World` on the worker threads.

Chunks that were never modified are generated again on load, so changing the materials of an existing world changes those chunks. Keep a world's materials stable, or start a new world.

## Terrain Materials

"Material" here means the rendering material, how a surface responds to
light, not the kind of voxel. By default every chunk is one mesh drawn with
the shared chunk material. A game can give a voxel type a material of its own:

```rust
use bevy::prelude::*;
use voxel_framework::prelude::*;

const ICE: TerrainMaterialId = TerrainMaterialId(1);

// 1. The voxel type names its material (default: TerrainMaterialId::DEFAULT).
//    impl VoxelType for MyVoxel {
//        fn material(&self) -> TerrainMaterialId {
//            match self { MyVoxel::Ice => ICE, _ => TerrainMaterialId::DEFAULT }
//        }
//    }

// 2. The game registers what is drawn for that id.
fn register_terrain_materials(
    mut terrain: ResMut<TerrainMaterials>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    terrain.register(
        ICE,
        materials.add(StandardMaterial {
            perceptual_roughness: 0.1,
            ..default()
        }),
    );
}
```

- **Any Bevy `Material`.** `register` takes a `Handle<M>` for any
  `M: Material`: a `StandardMaterial` or a type the game defines. The game adds
  the `MaterialPlugin` of its own types. The framework does not read the
  material; it only routes faces to it, so a new surface property needs no
  framework change.
- **Ids are the game's.** `TerrainMaterialId(u16)` has no meaning to the
  framework. An id with nothing registered is drawn with the shared chunk
  material, so a game that registers nothing renders as before. Registering
  `TerrainMaterialId::DEFAULT` replaces the shared material for every voxel
  type that names no other.
- **How it is drawn.** For each registered material present in a chunk, the
  mesh system keeps a child entity of the chunk marked with
  `ChunkMaterialSection { material }`, with its own mesh. Sections are
  despawned and hidden with their chunk, follow its LOD, and greedy merging
  stays within a material.
- **Cost.** One more mesh and one more draw call per registered material
  present in a chunk.
- **Vertex data.** Every terrain mesh has position, normal, UV (0 to 1 across
  each merged quad), vertex color (the voxel color in linear RGB, darkened by
  baked ambient occlusion) and `mesh::ATTRIBUTE_TEXTURE_LAYER`. `StandardMaterial`
  multiplies its base color by the vertex color.
- **Changing the registry at runtime** rebuilds the meshes of the loaded
  chunks.
- `mesh::generate_chunk_material_meshes(chunk, neighbors, step)` is the pure
  function behind it: one `(TerrainMaterialId, Mesh)` per material with
  visible faces.

See [`examples/terrain_materials.rs`](examples/terrain_materials.rs).

## Edge Chamfer

The mesher can cut the outward edges of the terrain with a flat facet, for a
faceted look on cubic voxels. It is off by default.

```rust
use bevy::prelude::*;
use voxel_framework::prelude::*;

fn main() {
    let mut app = App::new();
    app.insert_resource(MeshConfig {
        // Part of each face that is cut, as a fraction of the voxel (max 0.5).
        edge_chamfer: Some(0.15),
    });
}
```

- **Visual only.** It changes the chunk mesh and nothing else: collision,
  raycasts, mining, placement and saved chunks are the same.
- **Which edges.** Only convex edges of solid, opaque voxels, where nothing is
  drawn in front of either face. Voxels surrounded by others are untouched and
  flat seams between neighbors still merge into large quads.
- **Shading.** A chamfer facet has its own normal, halfway between the two
  faces. Its vertices take the color, baked ambient occlusion and texture
  layer of the face they border.
- **LOD.** Only LOD 0 is chamfered. LOD 1 meshes stay sharp.
- **Cost.** Each chamfered side of a quad adds 4 vertices, each convex corner
  4 and each chamfer that ends against another voxel 3. A lone voxel goes from
  24 to 216 vertices; a large flat surface gains only its outline. Rough,
  noisy terrain pays the most.
- **Chunk borders.** Chamfers continue across loaded neighbor chunks. Where
  the mesher cannot know the voxels (chunks that only share an edge or a
  corner) it closes the chamfer with a small cap that may be hidden inside
  the terrain.
- **Runtime changes** to `MeshConfig` rebuild the meshes of the loaded chunks.
- It works together with terrain materials: each material's mesh is chamfered.

Try it with `cargo run --example terrain_materials -- --chamfer 0.2`.

## Faces Exposed by Mining

The framework records which voxel faces were uncovered by edits since the
chunk was generated, so a terrain material can give mined surfaces a fresh
look and leave the original surface weathered. The framework only reports it;
how the two look is the game's material.

- **The record.** `Chunk::exposed_faces(x, y, z)` returns one bit per face
  (bit `i` = face index `i`: `0` +Y, `1` -Y, `2` +X, `3` -X, `4` +Z, `5` -Z).
  A generated chunk has none.
- **What fills it.** The [edit path](#editing-voxels) (`VoxelEdits`,
  `edit_voxel`, and the mining, placement and `set_voxel_at` functions built
  on it). Removing a voxel marks the
  faces of its drawn neighbors that looked at it, also across chunk borders.
  Filling a cell covers those faces again and they leave the record. The
  faces of a placed voxel are not exposed faces. `Chunk::set` alone does not
  touch the record (that is what keeps generation out of it).
- **What the material sees.** Every terrain mesh has the vertex attribute
  `mesh::ATTRIBUTE_FACE_EXPOSED` (`Float32`): `1.0` on the vertices of an exposed
  face, `0.0` elsewhere. A fresh face and an original face never merge into
  one quad. `StandardMaterial` and the built-in `ChunkMaterial` ignore the
  attribute; a game material registered in `TerrainMaterials` declares it in
  its `specialize` and reads it in its shader.
- **Saved with the chunk.** A chunk file with exposed faces has one more
  section after the voxel and state bytes: the marker `XFAC` and one byte per
  voxel (4 100 bytes). Chunks without exposed faces are written exactly as
  before, older saves load unchanged, and an older framework version ignores
  the section.
- **Limits.** A neighbor in a chunk that is not loaded when the edit happens
  is not marked. The record does not expire; `Chunk::clear_exposed_faces`
  and `set_exposed_faces` let the game manage it.

## Implementing a Custom Voxel Type

```rust
use voxel_framework::voxel::VoxelType;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum MyVoxel {
    #[default]
    Air,
    Dirt,
    Stone,
}

impl VoxelType for MyVoxel {
    fn name(&self) -> &'static str {
        match self {
            MyVoxel::Air => "Air",
            MyVoxel::Dirt => "Dirt",
            MyVoxel::Stone => "Stone",
        }
    }

    fn is_solid(&self) -> bool {
        !matches!(self, MyVoxel::Air)
    }

    fn color(&self) -> [f32; 4] {
        match self {
            MyVoxel::Air   => [0.0, 0.0, 0.0, 0.0],
            MyVoxel::Dirt  => [0.45, 0.30, 0.15, 1.0],
            MyVoxel::Stone => [0.50, 0.50, 0.50, 1.0],
        }
    }

    fn to_byte(&self) -> u8 {
        match self {
            MyVoxel::Air   => 0,
            MyVoxel::Dirt  => 1,
            MyVoxel::Stone => 2,
        }
    }

    fn from_byte(byte: u8) -> Self {
        match byte {
            1 => MyVoxel::Dirt,
            2 => MyVoxel::Stone,
            _ => MyVoxel::Air,
        }
    }
}
```

## Implementing a Custom Generator

```rust
use bevy::math::IVec3;
use voxel_framework::chunk::Chunk;
use voxel_framework::generator::ChunkGenerator;

pub struct MyGenerator;

impl ChunkGenerator<MyVoxel> for MyGenerator {
    /// Called on a background thread — must not access the Bevy World.
    fn generate(&self, coord: IVec3, chunk: &mut Chunk<MyVoxel>) {
        use voxel_framework::chunk::CHUNK_SIZE;

        for x in 0..CHUNK_SIZE {
            for y in 0..CHUNK_SIZE {
                for z in 0..CHUNK_SIZE {
                    let world_y = coord.y * CHUNK_SIZE as i32 + y as i32;
                    let voxel = if world_y < 0 {
                        MyVoxel::Stone
                    } else if world_y < 4 {
                        MyVoxel::Dirt
                    } else {
                        MyVoxel::Air
                    };
                    chunk.set(x, y, z, voxel);
                }
            }
        }
    }
}
```

Register it like any other generator:

```rust
use std::sync::Arc;
use voxel_framework::generator::{GeneratorPlugin, GeneratorResource};

app.add_plugins(GeneratorPlugin::<MyVoxel>::new())
   .insert_resource(GeneratorResource::<MyVoxel> {
       generator: Arc::new(MyGenerator),
   });
```

## Voxel Palette (DefaultVoxel)

`DefaultVoxel` is the neutral palette of a block world and the default `V` of
`VoxelCorePlugin` and `VoxelPlugin`:

| Variant | Byte | Variant | Byte |
|---|---|---|---|
| `Air` | 0 | `Snow` | 8 |
| `Grass` | 1 | `Water` | 9 |
| `Dirt` | 2 | `CoalOre` | 10 |
| `Stone` | 3 | `IronOre` | 11 |
| `Sand` | 4 | `Cobblestone` | 12 |
| `Wood` | 5 | `Sandstone` | 13 |
| `Leaves` | 6 | `Planks` | 14 |
| `Gravel` | 7 | `Brick` | 15 |

Before 0.15 this palette was named `DefaultTerrainVoxel` (still a deprecated
alias), and `DefaultVoxel` was the five-material asteroid palette (Air 0,
Rock 1, IronOre 2, SiliconCrystal 3, RareMineral 4), now `AsteroidVoxel`
behind the `asteroid` feature with the same bytes. A chunk stores voxel
bytes: a world saved with the old `DefaultVoxel` must be loaded with
`AsteroidVoxel`.

### Chunk opacity

Every solid default voxel is opaque. Air emits no geometry at either LOD.
`Water` is not solid but has a color (alpha 0.7), so its faces are drawn.
Without a texture array, chunks use an opaque shared `StandardMaterial` so
foreground terrain writes depth and occludes surfaces behind it.

Custom palettes that need the previous blended fallback must opt in before
startup:

```rust,no_run
use bevy::prelude::*;
use voxel_framework::render::ChunkMaterialConfig;

let mut app = App::new();
app.insert_resource(ChunkMaterialConfig {
    alpha_mode: AlphaMode::Blend,
    ..default()
});
```

This policy applies to every fallback chunk, not individual voxel types.
Blending retains the existing sorting limitations; it does not provide separate
opaque/translucent meshes or per-triangle sorting. The texture-array path is
unchanged and ignores this configuration. Existing fully specified
`ChunkMaterialConfig` literals must add `alpha_mode` or use
`..Default::default()`.

## Profiling

Compile with `--features tracing` to enable internal spans for hot paths
(mesh generation, chunk load/unload, async generation dispatch, occlusion,
collision, raycast). With the feature off the spans expand to nothing —
zero runtime overhead in default builds.

Add `--features tracy` to route spans to a [Tracy](https://github.com/wolfpld/tracy)
profiler client. Call `voxel_framework::profile::init_tracy()` from your `main()`
**before** constructing the Bevy `App` so the subscriber is installed first
(only one global tracing subscriber may be active at a time):

```rust,no_run
fn main() {
    #[cfg(feature = "tracy")]
    voxel_framework::profile::init_tracy();

    bevy::prelude::App::new()/* ... */.run();
}
```

## For AI Assistants and Code Agents

This repository includes compact orientation files for tools like ChatGPT,
Codex, Claude, and other code agents:

- [`llms.txt`](llms.txt) is the shortest high-signal summary: what the crate is,
  which files to read first, and the runtime contracts that matter.
- [`AGENTS.md`](AGENTS.md) explains how to build a game *with*
  `voxel-framework`: core abstractions, plugin choices, feature flags, commands,
  and common gotchas.
- [`CONTRACT.md`](CONTRACT.md) states what every game built on the framework has
  in common, what a game may change, what the framework never does, and which
  of those rules are still pending.
- [`docs/architecture.md`](docs/architecture.md) is the deeper architecture
  reference for plugin categories, runtime flow, persistence, interaction flow,
  and extension seams.
- Rustdoc remains the source of truth for public API signatures and examples.

If you pass this project to an AI assistant, start with `llms.txt`, then
`README.md`, then `AGENTS.md`, and only then dive into `src/lib.rs` / rustdoc.
That order gives the model the product intent before the implementation detail.


## License

LGPL-3.0-or-later. See [`LICENSE`](LICENSE).

The embedded Noto Sans fonts in `src/ui/` are licensed under the SIL Open Font
License 1.1 (see [`src/ui/OFL-NotoSans.txt`](src/ui/OFL-NotoSans.txt)). Example
asset credits are in [`assets/CREDITS.md`](assets/CREDITS.md).
