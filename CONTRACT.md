# The voxel-framework contract

This file says what every game built on voxel-framework has in common, what
a game may change, and what the framework never does. It is the reference
for deciding whether a change belongs in the framework and whether it is
breaking.

Each rule carries its status:

- **Holds**: the code does this today.
- **Pending (#n)**: the rule is decided, the code does not follow it yet, and
  issue #n tracks the work. Until then, the code is what it is: read the
  issue before relying on either.
- **Open (#n)**: the owner has not decided yet.

The rules are written as the target. A pull request that moves the code
toward a rule updates its status here in the same pull request.

## 1. Purpose and scope

Games built on the framework are structurally alike: block worlds of 16³
chunks, a first-person player, a small fixed hotbar, one-voxel mining and
placement, saves under one world directory (`worlds/<name>/` by default). They differ in content, visuals and
rules.

- A game changes **content** (voxel and item types, blocks, items, drops,
  recipes, stats, effects), **visuals** (materials, textures, themes, fonts,
  HUD definitions) and **rules** (what a stat or effect means, what damages
  the player, what a recipe needs) freely, through traits, registries and
  resources.
- A game changes the **structure** (player modes, inventory layout, area
  mining, input bindings) only through dedicated, named plugins or
  configuration the framework provides.
- The framework is a library of Bevy plugins. It has no `main`, no game and
  no editor.

## 2. World model

- Chunks are 16×16×16 voxels, stored flat with index `x*256 + y*16 + z`.
  A `ChunkCoord` unit is 16 world units. **Holds.**
- A voxel is one byte (`VoxelType::to_byte` / `from_byte`, 256 types) plus
  one state byte. Bits 0–2 of the state hold the placement face and belong
  to the framework; bits 3–7 belong to the game. **Holds.**
- Generation is seeded and deterministic: the same seed and chunk coordinate
  always give the same chunk, whatever the load order or thread.
  `ChunkGenerator::generate` runs off the main thread and never touches the
  Bevy `World`. **Holds** (generators are `Send + Sync`;
  `scripts/check-determinism.sh` runs in CI). Where the seed comes from is
  not unified: `WorldConfig::seed` and each generator's own configuration
  (for example the `seed` of the asteroid generator's `[asteroids]` section)
  are separate today.
- Every voxel edit goes through one API that marks the chunk dirty, records
  the edit for persistence and notifies meshing. **Holds**: `VoxelEdits` /
  `edit_voxel` / `edit_voxels`, used by mining, placement and
  `set_voxel_at` (#208). `Chunk::set` stays public for generators and chunk
  construction; on a loaded chunk it is a documented bypass.
- Streaming follows `ViewerPosition`, which the game (or `PlayerPlugin`)
  updates every frame. **Holds.**

## 3. Player

- The default player walks on the ground with gravity and jump, first
  person. Free flight is an opt-in mode. **Holds**
  (`PlayerMode::Grounded` is the default).
- Every death is one respawn: full health, at the spawn point, at rest, in
  the frame of the death. The game decides what causes damage and death.
  **Holds.**
- The inventory is untouched by death unless the game adds
  `DeathDropsPlugin<I>`. **Holds.**

## 4. Inventory and hotbar

- The hotbar has 9 slots (`HOTBAR_SLOTS`) and there is one equipment slot,
  both in `PlayerInventory`. The selected slot is the held item. **Holds.**
- The framework has no built-in storage container (owner's decision of
  2026-12-13: 9 + 1 only); extra storage is a `ContainerComponent` of the
  game's own. **Holds.**
- Stacks respect `ItemType::max_stack`; moving items between containers
  never creates or loses items. **Holds.**
- A larger or different layout comes only from a named plugin
  (`HotbarLayoutPlugin`), never from changing the default one. **Holds.**

## 5. Interaction

- Mining breaks one voxel, gated by the tool level; a larger area is the
  opt-in `AreaMiningPlugin`. **Holds.**
- Placement places the voxel of the held item and consumes one item.
  **Holds.**
- Reach is 6 world units (`INTERACTION_REACH`). Placement keeps it fixed; a
  game changes the reach of mining through `MiningConfig::reach` (owner's
  decision of 2026-12-13, #173). **Holds.**
- Gameplay input stops while the game is paused (`PauseState::Paused`, set
  by the pause menu or by the game) and while the window does not own input
  (unfocused, or the cursor not captured); half-done mining is discarded
  whenever the mining input stops. **Holds** for the built-in adapters,
  which run in `GameplayInputSystems`, and for the player (#195, #225).

## 6. Input

- The framework has one set of actions with default bindings, and a game
  rebinds them through one resource. The interaction camera is explicit.
  **Holds** (`InputAction`, `InputBindings`, `InteractionCamera`) for
  keyboard keys and mouse buttons; mouse look and the wheel are axes and are
  not bindings.

## 7. Game data

Decided by the owner on 2026-12-11 and 2026-12-13 (#179):

- **Traits are the engine contract.** `VoxelType` and `ItemType` are what
  meshing, collision, rendering and persistence read: solidity, opacity,
  color, texture layers, byte encoding, stack size.
- **Registries hold game data.** Mining level, drops, the item that places a
  voxel, stats and effects live in the registries (`BlockRegistry`,
  `ItemRegistry`, `BlockDropRegistry`, `StatSet`, `ActiveEffectSet`), and the
  gameplay systems read them.
- `BlockEngineProperties` is a read-only view derived from `VoxelType`, not
  a second source. **Holds.**
- Player health is a stat and status effects are active effects; the
  framework ships no built-in regeneration or poison. **Holds.**

Mining level, hardness and tool data come from the registries, and so do
the drops of a broken voxel and the voxel an item places. **Holds.**

## 8. Persistence

- Everything a world saves lives in one directory, `<root>/<name>/`
  (`worlds/<name>/` by default): modified chunks, player data, settings, the
  world manifest. `WorldStorage` is the one place that chooses the root and
  the name, or that nothing is saved. **Holds.**
- `world.json` is a read contract: it holds the world's identity
  (`schema_version`, `world_name`, `seed`, `spawn_position`,
  `load_distance`, `unload_distance`, `asteroids`), and
  `WorldConfig::from_storage` restores every one of those values. Game
  data (palette, items, drops, recipes) is not saved there: it lives in the
  registries. A field is added or removed only with a new
  `schema_version`. **Holds** (#185).
- Every saved file is written atomically, by one writer, chunk files carry a
  versioned header, and errors are logged through `bevy::log` (its `tracing`
  macros). The writer follows a symlinked save and rejects a target it
  cannot replace safely (read-only, not a regular file, a dangling link, a
  Unix file with several hard links). No world file is private: a new file
  gets the platform's default permissions, an existing one keeps its own.
  **Holds** (since the inventory moved to the same writer).
- Before 1.0, the save format may change in a 0.x minor release; the
  changelog says so. There is no long-term compatibility promise. **Holds.**

## 9. Presentation defaults

- Every UI, audio and visual plugin is a replaceable default: a game can
  leave it out and use its own. **Holds.**
- Built-in screens are styled through resources the game inserts (themes,
  fonts, layouts); each defaults to the built-in look. **Holds.**
- The default palette, sky and player mode are neutral, and the asteroid
  generator is optional. **Holds** (`DefaultVoxel` is a neutral block
  palette, the default sky a plain daytime color, and the asteroid generator
  is behind the `asteroid` feature).

## 10. Plugin rules

- Every plugin has one category: Engine, World Data, Gameplay, Default
  Implementation or Convenience. **Holds** (`src/plugin_category.rs`).
- Dependencies point one way: Convenience → Default Implementation →
  Gameplay → World Data → Engine. No cycles, no hidden dependency on a
  plugin the game did not add. **Holds** since #234: the top-level modules
  of `src/` have no dependency cycle, and `tests/it/module_cycles.rs` fails on
  any. #180 removed the cycles through `ui` and the mob spawner's dependency
  on the day cycle; #234 moved the types that closed the others to small
  internal modules below them (the generation and meshing labels, the sound
  requests, the voxel broken / placed messages, the item type), each still
  public at its old path.
- Generic plugins name no concrete voxel or item type. **Holds** since #180
  (`UiPlugin` no longer adds `PickupNotificationPlugin::<DefaultItem>`);
  `VoxelCorePlugin` and `VoxelPlugin` only default their type parameter to
  `DefaultVoxel`.
- New domain behavior starts outside Convenience; bundles only compose.
  **Holds.**

## 11. What the framework never does

- Name or assume a particular game.
- Define genre presets: classes, health or mana bars, poison, game modes.
  **Holds.**
- Read configuration from anywhere but `world.toml` in the working directory
  and the world directory chosen by `WorldStorage`. **Holds.**
- Turn on test automation by itself. **Holds.**

## 12. Versioning

The crate is pre-1.0. A change is breaking, and needs a 0.x minor release
with a migration note in the changelog, when it:

- changes a rule of this file, or moves a rule from Pending to Holds in a way
  that changes default behavior;
- removes or renames public API, or adds a variant to a public enum without
  `#[non_exhaustive]`;
- changes the save format;
- raises the MSRV or the Bevy version.

Additive changes (new plugins, types, fields with defaults) ship in patch
releases.
