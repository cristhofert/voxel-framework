# Design — neutral defaults

## Palette swap

`src/voxel.rs` keeps one built-in palette: the former `DefaultTerrainVoxel`
enum, renamed `DefaultVoxel`, with its bytes, colors, texture layers and
movement modifiers unchanged. `#[deprecated] pub type DefaultTerrainVoxel =
DefaultVoxel;` keeps old names compiling with a warning for one release. A
type alias cannot carry associated functions of its own, but it shares the
inherent impls (`block_definitions`), so `DefaultTerrainVoxel::Stone` and
`DefaultTerrainVoxel::block_definitions()` keep working.

The old enum moves verbatim to `src/generator/asteroid.rs` as `AsteroidVoxel`
(same bytes and colors), with its `block_definitions()` moved from
`src/content/mod.rs`. `AsteroidGenerator<V = AsteroidVoxel>`,
`AsteroidClass::default()` and `AsteroidMaterials::default()` keep producing
the same voxels, so the determinism of the asteroid field is unchanged.

Rationale for swapping instead of keeping both names: the default palette
should carry the default name; code that names the removed variants
(`Rock`, `SiliconCrystal`, `RareMineral`) fails to compile, which points every
asteroid game at the migration note. The only silent change is the meaning
of bytes 1–4 in saves written with the old palette, documented in the
changelog.

Generic implications: the default type parameters `V = DefaultVoxel` of
`VoxelCorePlugin`, `VoxelPlugin` and `VoxelContentPlugin` stay as written and
now resolve to the neutral palette. No new trait, no `PhantomData` change.

## Asteroid feature

`Cargo.toml`: `asteroid = []`, not in `default`. `src/generator/mod.rs`
declares `#[cfg(feature = "asteroid")] pub mod asteroid;`. Nothing outside
the module depends on it after the change: `WorldConfig` loses its asteroid
fields, the prelude loses its re-exports, `region.rs` only names asteroids in
docs, and the tests that used asteroid chunks as convenient solid input
switch to the neutral palette or to small local generators. The asteroid
tests in the module and the asteroid integration tests are compiled only with
the feature.

`AsteroidConfigToml` moves from `world::config` to `generator::asteroid`, gets
`#[serde(default)]` and three functions: `from_toml_str(&str)` and
`from_file(path)` read the `[asteroids]` table of a whole document (absent
table → defaults), and `to_config()` / `build_generator()` replace
`WorldConfig::asteroid_config()` / `build_asteroid_generator()`. This keeps
`world.toml` the single configuration file (CONTRACT §11) while the generator
owns its own section.

`basic_world` and `visual_check` gain `asteroid` in `required-features`, use
`AsteroidVoxel`, and read their generator from the example TOML through
`AsteroidConfigToml`. Their explicit `PlayerMode::FreeFlightAnchored` stays;
`visual_check`'s starfield default comes from its `[skybox]` or an explicit
`SkyboxConfig`, so its pictures do not change.

## Player default

`impl Default for PlayerMode` returns `Grounded { gravity: 20.0, jump_speed:
8.0 }` (the values the docs already call typical). `RollMode::default()` stays
`Continuous`. No system order changes. Tests that exercise free flight set
the mode explicitly instead of relying on the default.

## Sky default

`pub const DEFAULT_SKY_COLOR: Color = Color::srgb(0.53, 0.75, 0.95);` in
`src/skybox/mod.rs`. `SkyboxMode::default()` → `Color(DEFAULT_SKY_COLOR)`.
`SkyboxConfigToml::default().mode` → `"color"`; `build_skybox_config` uses
`DEFAULT_SKY_COLOR` when `background_color` is `None`. No system order
changes: the `Color` mode only writes `ClearColor` at `Startup`.

## DefaultItem

Remove `RockFragment`, `Crystal`, `RareMineral` and `IronOreItem` from the
enum, `name`, `color`, `to_byte`, `from_byte`, `item_definitions` and every
match. The remaining bytes are unchanged; 20–22 fall to the `_ => Empty`
arm. Tests that used the removed variants as "some other item" use
`Cobblestone`, `Coal` or `IronIngot` instead.

## Docs

`stats` and `effects` module examples use neutral ids (`"stamina"`,
`"slowness"`). The player module doc describes the three modes with grounded
first. README, AGENTS.md, `lib.rs` crate docs, CONTRACT §3/§9 (Pending →
Holds) and the CHANGELOG with the migration list.
