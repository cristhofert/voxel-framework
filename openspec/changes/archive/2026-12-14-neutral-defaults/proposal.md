# Neutral defaults

Issue #177 (audit of 2026-12-11, finding C3). Several defaults come from a
space-mining setting instead of a neutral block world: the default voxel
palette, the default player mode, the default sky, the asteroid generator in
the core configuration and the prelude, asteroid items in `DefaultItem`, and
suit-oxygen doc examples. `CONTRACT.md` §3 and §9 mark this as Pending
(#177).

Scope (owner's decisions of 2026-12-13):

- **Palette names swap.** `DefaultVoxel` gets today's `DefaultTerrainVoxel`
  content and byte mapping (Air, Grass, Dirt, Stone, …, Brick).
  `DefaultTerrainVoxel` stays one release as a deprecated alias of
  `DefaultVoxel`. The old five-material palette becomes `AsteroidVoxel` in
  `generator::asteroid`, with the same bytes (Air 0, Rock 1, IronOre 2,
  SiliconCrystal 3, RareMineral 4) and its `block_definitions()`.
- **Asteroid generator behind a feature.** New Cargo feature `asteroid`,
  **not** in `default`. It gates `generator::asteroid` (generator, materials,
  classes, minerals, `AsteroidVoxel`, `AsteroidConfig`) and the new
  `AsteroidConfigToml`, which reads the `[asteroids]` section of a TOML file
  itself. `WorldConfig` loses `asteroids`, `build_asteroid_generator()` and
  `asteroid_config()`; an `[asteroids]` table in `world.toml` is ignored by
  `WorldConfig` (unknown keys were already ignored). The prelude no longer
  re-exports any asteroid type.
- **Grounded player by default.** `PlayerMode::default()` is
  `Grounded { gravity: 20.0, jump_speed: 8.0 }`. Free flight is opt-in. The
  player module doc no longer presents the player as an astronaut.
- **Plain sky by default.** `SkyboxMode::default()` is `Color` with a light
  daytime blue (`DEFAULT_SKY_COLOR`). The `[skybox]` section of
  `world.toml` defaults to `mode = "color"`, and `"color"` without
  `background_color` uses that blue. The starfield stays as an explicit mode.
- **`DefaultItem` trimmed.** `RockFragment`, `Crystal`, `RareMineral` and the
  deprecated `IronOreItem` are removed; their bytes (20, 21, 22) are no
  longer produced and `from_byte` maps them to `Empty`.
- Neutral doc examples in `stats` and `effects` (no suit oxygen).

Out of scope: the example rename (#178), the plugin dependency rules (#180),
the rest of the prelude trim (#183).

Affected modules: `src/voxel.rs`, `src/generator/` (`asteroid.rs`, `mod.rs`,
`terrain.rs`), `src/world/config.rs`, `src/skybox/mod.rs`,
`src/player/mod.rs`, `src/items/inventory.rs` and the item tests in
`src/items/`, `src/crafting/`, `src/ui/`, `src/world/`, `src/content/mod.rs`,
`src/stats/mod.rs`, `src/effects/mod.rs`, `src/lib.rs`, `src/prelude.rs`,
`Cargo.toml`, the examples that use the asteroid generator (`basic_world`,
`visual_check`: `required-features` gain `asteroid`) or the old palette, and
the integration tests. Docs: README, AGENTS.md, CONTRACT.md, CHANGELOG.

## Consumer impact

Breaking (0.15.0). Code that names `DefaultVoxel::Rock`, `IronOre`'s old
byte, `SiliconCrystal` or `RareMineral`, any asteroid type, the removed
`WorldConfig` items or the removed `DefaultItem` variants stops compiling.
Code that relied on the defaults without naming them (no type parameter on
`VoxelCorePlugin`/`VoxelPlugin`, `PlayerConfig::default()`,
`SkyboxConfig::default()`) compiles and behaves differently.

## Migration

- `VoxelPlugin`/`VoxelCorePlugin` without a type parameter, or with
  `DefaultVoxel` and the old materials: enable the `asteroid` feature and use
  `AsteroidVoxel` everywhere the old `DefaultVoxel` was named, or define an
  own `VoxelType`.
- `DefaultTerrainVoxel` → `DefaultVoxel` (the alias warns).
- 6DOF default: `PlayerConfig { mode: PlayerMode::FreeFlightSixDof { roll_mode:
  RollMode::Continuous }, .. }`.
- `[asteroids]` / `build_asteroid_generator()`: feature `asteroid`, then
  `AsteroidConfigToml::from_file("world.toml")?.build_generator()` (or
  `.to_config()` for `with_materials`).
- Starfield default: insert `SkyboxConfig { mode:
  SkyboxMode::Starfield(StarfieldConfig::default()) }`, or set
  `[skybox] mode = "starfield"`.
- Removed `DefaultItem` variants: an own `ItemType`.
- **Saved worlds**: a chunk stores voxel bytes. Worlds saved with the old
  `DefaultVoxel` must be loaded with `AsteroidVoxel`; loaded with the new
  `DefaultVoxel`, bytes 1–4 read as Grass, Dirt, Stone and Sand. Item bytes
  20–22 load as empty slots.

Rollback: revert the PR. No file format changes; only the meaning the
default types give to existing bytes.
