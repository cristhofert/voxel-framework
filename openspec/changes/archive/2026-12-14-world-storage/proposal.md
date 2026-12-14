# Where world data is stored

Issue #196. `CONTRACT.md` section 8: "Choosing the root directory, and
running without saving, is Pending (#196)."

## Problem

- Every saved path is fixed relative to the working directory:
  `./worlds/{name}/chunks` (`PersistencePlugin`), `./worlds/{name}`
  (`WorldDataDir`, player data and manifest), `worlds/{name}/settings.json`
  (`SettingsPlugin`). A binary started from another directory creates
  `worlds/` there.
- The world is named separately in `PlayerPlugin::with_world`,
  `PersistencePlugin::with_world`, `SettingsPlugin::with_world` and
  `WorldDataDir`, and `PlayerPlugin` always inserts `WorldDataDir` for
  `"world"` when it is built, overwriting any value the game inserted before.
- `PlayerPlugin` always reads and writes `player_data.json`, so tests and
  tools cannot run the player without writing to disk.

## Scope (owner's decision of 2026-12-13)

- New resource `WorldStorage`, the only place where the storage of a world is
  chosen: a root directory (default `worlds`, relative to the working
  directory as today) and a world name (default `world`), or no storage at
  all (`WorldStorage::disabled()`).
- Every plugin that reads or writes world files reads `WorldStorage` when it
  uses a path, not when it is built, and initializes the default when the
  game did not insert one: `PersistencePlugin` (chunks), `PlayerPlugin`
  (`player_data.json`), `SettingsPlugin` (`settings.json`) and
  `WorldManifestPlugin` (`world.json`). The game inserts the resource before
  or after the plugins.
- With `WorldStorage::disabled()` nothing is read from or written to disk by
  those plugins: chunks are generated and never restored or saved, the
  player spawns at `PlayerConfig::spawn_position`, settings keep their
  configured values, no manifest is written.
- Removed (breaking, owner's choice over deprecation): `PlayerPlugin::with_world`,
  `PersistencePlugin::with_world`, `SettingsPlugin::with_world`,
  `WorldDataDir`, `PersistenceConfig::save_dir`, `SettingsFile`,
  `PersistedSettings::save` / `load` (by world name), `WorldConfig::world_data_dir`.
  `WorldConfig::from_world_dir(name)` becomes
  `WorldConfig::from_storage(&WorldStorage)`. `SettingsPlugin` becomes a unit
  struct.
- `try_load_chunk`, `save_spawn_position` and `load_spawn_position` take
  `impl AsRef<Path>` instead of `&str`; existing `&str` callers still compile.

Out of scope: the on-disk layout and formats (unchanged, existing saves load
as before), atomic writes and the chunk header (#182), the item persistence
functions (they already take explicit paths), `WorldConfig::world_name`
(still read from `world.toml` and recorded in the manifest; it no longer
names a folder by itself).

## Affected modules

`src/world/storage.rs` (new), `src/world/persistence.rs`, `src/world/mod.rs`,
`src/world/manifest.rs`, `src/world/config.rs`, `src/generator/systems.rs`,
`src/mesh/systems.rs`, `src/player/mod.rs`, `src/player/persistence.rs`,
`src/settings.rs`, `src/settings/custom.rs`, `src/prelude.rs`, examples
`basic_world` and `survival_terrain` (+ `basic_world.md`), `tests/integration_tests.rs`,
README, AGENTS.md, `docs/architecture.md`, CHANGELOG, `CONTRACT.md`.

## Consumer impact

Breaking (0.15.0). Code that names the world in a plugin constructor, reads
`WorldDataDir`, `PersistenceConfig::save_dir` or `SettingsFile` stops
compiling. Saves do not move: the default `WorldStorage` resolves to the same
`worlds/{name}/` directories.

## Migration

- `PlayerPlugin::with_world(n)`, `PersistencePlugin::with_world(n)`,
  `SettingsPlugin::with_world(n)` → `PlayerPlugin::new()`,
  `PersistencePlugin::new()`, `SettingsPlugin`, plus once
  `app.insert_resource(WorldStorage::new("worlds", n))`.
- A temporary directory for tests: `WorldStorage::new(temp_dir.path(), "test")`.
- No disk at all: `WorldStorage::disabled()`.
- `WorldDataDir` → `WorldStorage::world_dir()`; `PersistenceConfig { save_dir, .. }`
  → `WorldStorage::chunks_dir()`; `SettingsFile` → `WorldStorage::settings_file()`.
- `PersistedSettings::save(n)` / `load(n)` → `save_to(path)` / `load_from(path)`.
- `WorldConfig::from_world_dir(n)` → `WorldConfig::from_storage(&WorldStorage::new("worlds", n))`.

## Rollback

Revert the PR. The on-disk layout is unchanged, so saves written by either
version load in the other.
