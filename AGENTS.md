# AGENTS.md — Building a game **with** voxel-framework

This file orients an AI agent (or a new contributor) who is **consuming**
`voxel-framework` to build a game. It is the fast mental model plus the
non-obvious runtime contracts. For the deep API, read the rustdoc
(`cargo doc --open`) and the [README](./README.md).

> Not building a game *with* the crate but working *on* the crate itself?
> See [Working on the crate itself](#working-on-the-crate-itself) below — that
> covers the repo's own workflow.

---

## Stability & scope

`voxel-framework` 0.11 is the current package line intended for real Bevy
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
world streaming, PBR rendering, mining/placement, and an optional 6DOF player.

Add it to your `Cargo.toml` (see the README Quick Start for git/tag forms) and:

```rust
use voxel_framework::prelude::*;
```

The prelude re-exports every public type you normally need.

## Core model (three abstractions)

- **`VoxelType`** (trait, `src/voxel.rs`) — every voxel palette implements it:
  is-solid, render color, and byte (de)serialization for persistence. The
  built-in **`DefaultVoxel`** enum (Air, Rock, IronOre, SiliconCrystal,
  RareMineral) works out of the box.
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
| Default Implementation | Replaceable presentation defaults | `UiPlugin`, `VoxelHudPlugin`, `SkyboxPlugin`, `FragmentPlugin`, `DefaultAudioPlugin` |
| Convenience | Compatibility bundles and adapters | `VoxelCorePlugin<V>`, `VoxelPlugin<V>`, `MiningInputPlugin<V, I>`, `PlacementInputPlugin<V>` |

`VoxelCorePlugin<V>` and `VoxelPlugin<V>` remain useful starting points, but
they are convenience bundles rather than the primary architecture:

| Bundle | Gives you | Use when |
|---|---|---|
| `VoxelCorePlugin<V>` | Engine foundation plus mining and placement primitives | You want to own UI, audio, and other presentation choices |
| `VoxelPlugin<V>` | Core plus selected defaults: skybox, SFX events, hotbar with `items`, fragments, and UI | You want a quick prototype or example |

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
        generator: std::sync::Arc::new(AsteroidGenerator::new(AsteroidConfig::default())),
    })
    .run();
```

### Quick-start bundle

```rust
App::new()
    .add_plugins(DefaultPlugins)
    .add_plugins(VoxelPlugin::<DefaultVoxel>::new())
    .add_plugins(GeneratorPlugin::<DefaultVoxel>::new())
    .add_plugins(PersistencePlugin::<DefaultVoxel>::with_world("world"))
    .insert_resource(GeneratorResource::<DefaultVoxel> {
        generator: std::sync::Arc::new(AsteroidGenerator::new(AsteroidConfig::default())),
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
messages. Snapshot APIs are deterministic inspection tools, not persistence or
a JSON/config DSL.

The plugin can coexist with `UiPlugin` and custom Bevy UI. Migrate a custom
overlay element by element: preserve the game-owned query, publish its neutral
view value explicitly, verify the retained replacement, then remove the old UI
entity. Do not invent automatic stats/effects bridges, player discovery,
gameplay rules, or genre presets. See [`docs/hud.md`](./docs/hud.md) and the
feature-independent [`examples/hud.rs`](./examples/hud.rs).

## Runtime contracts & gotchas (the things that bite)

These are not obvious from the type signatures — get them wrong and it silently
does nothing:

1. **`ViewerPosition` must be updated every frame.** Streaming loads/unloads
   chunks around it. If your game never writes it, no chunks stream in. Keep it
   in sync with your camera in an `Update` system.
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
6. **Chunks are 16³.** Index math is `x*256 + y*16 + z`. Coordinates are in chunk
   units (1 unit = 16 world units) via `ChunkCoord`.

## Cargo features

| Feature | Default | Purpose |
|---------|---------|---------|
| `items` | yes | Inventory, hotbar, drops, pickup UI |
| `crafting` | yes (implies `items`) | Recipe registry, crafting |
| `mobs` | yes | Hostile/passive mob AI |
| `tracing` | no | Internal profiling spans on hot paths |
| `tracy` | no (implies `tracing`) | Route spans to a Tracy client |

## Commands

| Command | Environment | Purpose |
|---|---|---|
| `cargo check` | Headless | Verify compilation; use this, never `cargo build` |
| `cargo test` | Headless | Run pure-logic and selected runtime tests |
| `cargo run --example content_definitions` | Headless; requires `items` (enabled by default) | Inspect author-defined blocks, items, and drops |
| `cargo run --example stats_definitions` | Headless | Inspect author-defined global/entity stats |
| `cargo run --example effect_definitions` | Headless | Inspect author-defined global/entity effects |
| `cargo run --example hud` | Headless; feature-independent | Inspect neutral retained HUD definitions, same-frame publication, and updates |
| `cargo run --example basic_world` | Graphical; display required; requires `items` (enabled by default) | Run the small playable asteroid example |
| `cargo run --example minetest` | Graphical; display required; requires `items`, `crafting`, and `mobs` (enabled by default) | Run the larger integration example |

## Where to look next

- **[README.md](./README.md)** — full guide: world config, persistence, LOD,
  occlusion, mining/placement, player, custom voxel types, custom generators.
- **[examples/basic_world.rs](./examples/basic_world.rs)** — minimal working game
  (asteroid world, texture array, player). Walkthrough in
  [examples/basic_world.md](./examples/basic_world.md).
- **[examples/minetest.rs](./examples/minetest.rs)** — advanced example
  (`items,crafting,mobs`).
- **[examples/content_definitions.rs](./examples/content_definitions.rs)**,
  **[examples/stats_definitions.rs](./examples/stats_definitions.rs)**, and
  **[examples/effect_definitions.rs](./examples/effect_definitions.rs)** —
  headless examples of the author-defined horizontal APIs.
- **[docs/hud.md](./docs/hud.md)** and
  **[examples/hud.rs](./examples/hud.rs)** — retained HUD publication,
  scheduling, migration, fallbacks, inspection, and a neutral headless example.
- **`src/prelude.rs`** — the full list of re-exported public types.
- **`src/lib.rs`** — crate-level rustdoc with the plugin architecture overview.

## Working on the crate itself

This part is for agents and contributors changing `voxel-framework`, not
consuming it.

### Commands

```sh
# Check for compile errors (use this instead of build)
cargo check
cargo check --example basic_world

# Run tests (no display required — tests use pure logic)
cargo test
cargo test <test_name>         # run a single test

# Run the bundled example (requires a display)
cargo run --example basic_world
```

**Never run `cargo build` after changes** — `cargo check` is sufficient and much faster.

### Architecture

`voxel-framework` is a reusable **Bevy 0.18** library crate. Games depend on it and compose its plugins. It is **not** a game — there is no `main.rs`.

The 0.11 line has **Rust MSRV 1.89**: Bevy 0.18.1 and `bevy_ecs` declare
1.89.0. Verify with `cargo +1.89.0 check --locked --lib` and
`cargo +1.89.0 check --locked --lib --no-default-features`, not latest stable.
The dedicated Linux CI lane resolves its own lockfile because `Cargo.lock` is
ignored; a local locked check proves only that local dependency resolution.

#### Plugin composition

The public architecture is a **flat Bevy plugin catalog**, not a hierarchy of
hidden super-plugins. Every plugin has one primary category:

| Category | Purpose |
|---|---|
| Engine | Foundation for streamable/renderable voxel worlds |
| World Data | Chunk generation, persistence, sources, manifests |
| Gameplay | Reusable rules/interactions: mining, placement, player, items, drops, crafting, mobs |
| Default Implementation | Replaceable UI/audio/visual defaults |
| Convenience | Compatibility bundles, input adapters, examples/prototyping helpers |

`src/plugin_category.rs` defines marker traits for those categories. They are
documentation/API classification markers; Bevy still composes everything
through the normal `Plugin` trait.

`VoxelCorePlugin` and `VoxelPlugin` are **Convenience** bundles kept for
compatibility and quick starts:

- `VoxelCorePlugin` composes Engine plugins plus the lightweight Gameplay
  primitives `MiningPlugin` and `PlacementPlugin`.
- `VoxelPlugin` composes `VoxelCorePlugin` plus selected defaults:
  `FragmentPlugin`, `SkyboxPlugin`, `SfxPlugin`, `HotbarPlugin` when `items` is
  enabled, and `UiPlugin`.

New domain behavior should not start in Convenience. Put it in Engine, World
Data, Gameplay, or Default Implementation first; use Convenience only to
compose/adapt existing pieces.

Games pick explicit plugins or use a convenience bundle:

```rust
// Historical core runtime convenience bundle
.add_plugins(VoxelCorePlugin::<DefaultVoxel>::new())
.add_plugins(GeneratorPlugin::<MyVoxel>::new())

// Quick-start convenience bundle for examples/prototypes
.add_plugins(VoxelPlugin::<DefaultVoxel>::new())
```

`GeneratorPlugin<V>` and `PersistencePlugin<V>` are always opt-in — they require the user to provide a `GeneratorResource<V>`.

#### Generic voxel type `V: VoxelType`

The core data structures (`Chunk<V>`, `GeneratorPlugin<V>`, `MeshPlugin<V>`, etc.) are generic over any type implementing `VoxelType` (trait in `src/voxel.rs`). `DefaultVoxel` is the built-in enum (Air, Rock, IronOre, SiliconCrystal, RareMineral).

#### Module map

| Path | Purpose |
|---|---|
| `src/voxel.rs` | `VoxelType` trait, `DefaultVoxel`, `VoxelPalette` |
| `src/chunk/` | `Chunk<V>` (16³ flat-array), `ChunkCoord`, coordinate utilities, binary persistence |
| `src/noise/` | Seed-based value noise, FBM, `hash3` — no external noise crates |
| `src/generator/` | `ChunkGenerator<V>` trait + `GeneratorPlugin`; `asteroid/` = built-in generator |
| `src/mesh/` | Greedy meshing (`generate_chunk_mesh`), `MeshPlugin`, LOD (`lod.rs`), neighbor-aware meshing |
| `src/world/` | Streaming (`loading.rs`), `ChunkManager`, `ViewerPosition`, `WorldConfig`, raycast, collision, mining, placement, occlusion, persistence |
| `src/render/` | `RenderPlugin`, shared `StandardMaterial`, `ChunkMaterial` |
| `src/player/` | 6DOF jetpack player (`PlayerPlugin`, `spawn_player`, capsule collision helpers) |
| `src/items/` | `Inventory`, `HotbarState`, `DroppedItem`, `DropTable`, item persistence |
| `src/ui/` | `CrosshairPlugin`, `LoadingScreenPlugin`, `HotbarUiPlugin`, `PickupNotificationPlugin` |
| `src/skybox/` | `SkyboxPlugin` with `SkyboxMode` (e.g. starfield) |
| `src/audio/` | `SfxPlugin`, `SfxEvent`, `SfxRequest` |
| `src/fragments/` | `FragmentPlugin` for voxel fragment particles |
| `src/prelude.rs` | Convenience re-export of all public types |

#### Key design decisions

- **Chunks are 16×16×16** (`CHUNK_SIZE = 16`), stored as a flat `Vec<V>` with index `x*256 + y*16 + z`.
- **Greedy meshing** merges coplanar faces of the same voxel type. LOD reduces detail by sampling at a larger step size. There are **2 LOD levels** (`src/mesh/lod.rs`): LOD 0 (step 1) for distance < 200 units, LOD 1 (step 2) for distance ≥ 200 units (`LOD0_MAX_DISTANCE = 200.0`).
- **World streaming** uses `ViewerPosition` (must be updated every frame by the game) to load/unload chunks via `ChunkLoadRequest` / `ChunkUnloadRequest` events.
- **Generators run on background threads** — `ChunkGenerator::generate` must not access the Bevy `World`.
- **Mining/Placement are pure functions** — `tick_mining`, `stop_mining`, `try_place_voxel`, `tick_placement` are called from the game's own systems; the plugins only initialize resources and message types.
- **TOML config** is loaded from `world.toml` in the working directory at startup. Missing file falls back to defaults.
- **`examples/` and `assets/` are tracked** — example sources and their demo assets live in the repo so `cargo run --example basic_world` works after a clean clone. The `assets/` entry in `.gitignore` only prevents new additions; existing files remain tracked.

#### Bevy features used

The library depends on bevy with `default-features = false` and only enables: `bevy_asset`, `bevy_render`, `bevy_pbr`, `bevy_core_pipeline`, `multi_threaded`, `bevy_ui`, `bevy_text`, `bevy_sprite`, `bevy_state`, `bevy_audio`, `vorbis`. Games add `bevy_winit` and platform features themselves.

#### Example features

Examples gate on features: `basic_world` requires `items`; `minetest` requires `items,crafting,mobs`.

### Spec-Driven Development (SDD)

This repo uses **hybrid SDD** for substantial changes. Files in `openspec/`, observations in engram. See [`docs/sdd/workflow.md`](docs/sdd/workflow.md) for the full workflow and [`docs/sdd/conventions.md`](docs/sdd/conventions.md) for what counts as substantial.

**Quick reference**:
- Substantial change → run `/sdd-new <change-name>` then `/sdd-ff` (proposal → spec → design → tasks) → `/sdd-apply` → `/sdd-verify` → `/sdd-archive`.
- Trivial change (typo, internal refactor, doc tweak that tracks an accepted spec) → straight to PR, no SDD.
- Engram topic keys: `sdd-init/voxel-framework` for project context; `sdd/<change>/<artifact>` for change artifacts.
- On `/sdd-archive`, public-API changes propagate to `README.md` / `CHANGELOG.md` so docs don't drift from the spec.

When uncertain, default to substantial and start with `/sdd-explore <topic>` — exploration is cheap.

### Incoming requests

At the start of a session, list open requests:

```sh
gh issue list --label game-request --state open
```

Evaluate each against CONTRACT.md. Implement it as a generic feature, never game-specific. When done, close it with a comment describing the new public API. If it breaks the contract, comment why and label it wontfix.
