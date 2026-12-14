# World config sections and the world manifest

Issue #185 (audit of 2026-12-11, finding I7).

Owner's decisions of 2026-12-13: option **A** for both decisions below.

## Problem

- `WorldConfig::lighting` (`[lighting]` in `world.toml`) is parsed and
  applied by no system; it is only copied into `world.json`.
- `WorldConfig::skybox` (`[skybox]`) is read only by
  `WorldConfig::build_skybox_config`, which no system or example calls.
  `SkyboxPlugin` reads `SkyboxConfig`; `SceneLightingPlugin` reads
  `SceneLightingConfig`. The two sections are a second, dead source.
- `world.json` (`WorldManifest`) is read back only by
  `WorldConfig::from_world_dir`, which takes `world_name`, `seed`,
  `spawn_position` and the two distances. `voxel_palette`, `items`,
  `drop_overrides`, `crafting_recipes`, `audio`, `player_speed`,
  `sun_illuminance` and `ambient_brightness` are written and never read.
- Found while reading: `from_world_dir` fills `asteroids` with the defaults,
  so the second run of `basic_world` builds its generator from
  `AsteroidConfigToml::default()` instead of the radii of
  `examples/basic_world.toml`: unmodified chunks come out different when a
  saved world is reopened.

## Decision 1: `[lighting]` and `[skybox]`

Options:

- **A. Remove them** from `WorldConfig` with `LightingConfig`,
  `SkyboxConfigToml` and `build_skybox_config`. Lighting and sky are
  configured only through `SceneLightingConfig` and `SkyboxConfig`, which a
  game builds in Rust (or from its own file).
- B. Have `SceneLightingPlugin` / `SkyboxPlugin` read them. That makes
  `world.toml` a second configuration language for presentation plugins
  (AGENTS.md: no file schema competing with the Rust API), couples two
  Default Implementation plugins to the core `WorldConfig`, and the old
  fields do not map onto the current types (`SunConfig` has a direction and
  color, `[lighting]` has neither; #177 changes the default sky).

Recommendation: **A**.

## Decision 2: what `world.json` is

Options:

- **A. A read contract.** `world.json` holds the world's identity, what is
  needed to reopen it the same way: `schema_version` (raised to 2),
  `world_name`, `seed`, `spawn_position`, `load_distance`,
  `unload_distance` and `asteroids`. `WorldConfig::from_world_dir` restores
  all of them (fixing the asteroid bug above). The write-only fields are
  dropped; the palette, items, drops and recipes are game data that the
  registries already expose (`snapshot()` on the block, item and drop
  registries, `CraftingRegistry::recipes`). With no registry
  to read, `WorldManifestPlugin` stops being generic and stops requiring
  the `crafting` feature. A version-1 file still reads: its extra fields
  are ignored and a missing `asteroids` takes the defaults.
- B. A debug dump. Keep every field, document that nothing reads it and
  that its shape may change; drop only `sun_illuminance` and
  `ambient_brightness`. `from_world_dir` stays as it is (and so does the
  asteroid bug, unless fixed separately).

Recommendation: **A**. CONTRACT.md section 8 records the decision.

## Consumer impact (breaking, 0.15.0)


- `WorldConfig::lighting`, `WorldConfig::skybox`, `LightingConfig`,
  `SkyboxConfigToml` and `build_skybox_config` are removed. A `world.toml`
  that still has `[lighting]` or `[skybox]` keeps parsing; the sections are
  ignored.
- `WorldManifest` loses its palette, item, drop, recipe, audio, player and
  lighting fields, and gains `asteroids`. `VoxelPaletteEntry`, `ItemEntry`,
  `RecipeEntry` and `DropEntry` are removed.
- `WorldManifestPlugin::<V, I>::new(name)` becomes `WorldManifestPlugin`;
  the module and the prelude export no longer need `crafting`.

Affected: `src/world/config.rs`, `src/world/manifest.rs`, `src/world/mod.rs`,
`src/prelude.rs`, `src/plugin_category.rs`, examples `basic_world` and
`minetest` (and their `.toml`), README, AGENTS.md if needed,
`docs/architecture.md`, CONTRACT.md, CHANGELOG.

## Migration

- `[lighting]` → insert `SceneLightingConfig` and add `SceneLightingPlugin`.
- `[skybox]` / `build_skybox_config()` → insert `SkyboxConfig` before
  `SkyboxPlugin`.
- `WorldManifestPlugin::<V, I>::new("Name")` → `WorldManifestPlugin`.
- Tools that read the palette, recipes or drops from `world.json` → the
  registries' `snapshot()` methods and `CraftingRegistry::recipes`.

Rollback: revert the PR. Worlds written by the new version carry
`schema_version: 2` without the dropped fields; the old reader required
those fields, so after a rollback delete `worlds/<name>/world.json` (it is
rewritten on the next start).
