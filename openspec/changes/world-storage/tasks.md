# Tasks

## Scaffolding

- [x] 1. Failing tests: `WorldStorage` paths (default, chosen root, disabled); autosave under a chosen root and without storage; player data under a chosen root, saved spawn, without storage, storage inserted after the plugin; settings under a chosen root and without storage; `WorldConfig::from_storage` without storage.

## Core

- [x] 2. `src/world/storage.rs` with `WorldStorage`; re-exports.
- [x] 3. Chunks: `PersistenceConfig` without `save_dir`, `chunk_dir` helper, autosave, restore, unload save; `try_load_chunk` takes `AsRef<Path>`; remove `WorldDataDir` and `PersistencePlugin::with_world`.
- [x] 4. Player: spawn load/save from `WorldStorage`; remove `PlayerPlugin::with_world`; `save_spawn_position` / `load_spawn_position` take `AsRef<Path>`.
- [x] 5. Settings: `SettingsPlugin` unit struct, systems read `WorldStorage`; remove `SettingsFile`, `PersistedSettings::save` / `load`.
- [x] 6. Manifest and `WorldConfig::from_storage`; remove `world_data_dir`.

## Examples and docs

- [x] 7. Examples `basic_world`, `survival_terrain`, `basic_world.md`; integration tests.
- [x] 8. README, AGENTS.md, `docs/architecture.md`, CHANGELOG (with migration), `CONTRACT.md` sections 8 and 11.

## Verify

- [x] 9. fmt, both clippy lanes, `cargo doc`, `scripts/check-examples.sh`, tests in both feature sets, doctests of touched modules; `verify-report.md`.
