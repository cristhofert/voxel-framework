# Design — `world-storage`

## `WorldStorage`

`src/world/storage.rs`, re-exported from `world` and the prelude.

```rust
#[derive(Resource, Clone, Debug, PartialEq, Eq)]
pub struct WorldStorage { location: Option<(PathBuf, String)> }

impl Default for WorldStorage  // root "worlds", world "world"
impl WorldStorage {
    pub fn new(root: impl Into<PathBuf>, world: impl Into<String>) -> Self;
    pub fn disabled() -> Self;
    pub fn is_enabled(&self) -> bool;
    pub fn root(&self) -> Option<&Path>;
    pub fn world(&self) -> Option<&str>;
    pub fn world_dir(&self) -> Option<PathBuf>;     // root/world
    pub fn chunks_dir(&self) -> Option<PathBuf>;    // root/world/chunks
    pub fn settings_file(&self) -> Option<PathBuf>; // root/world/settings.json
}
```

Decisions:

- **Private fields, constructors and accessors.** A future variant (for
  example a read-only mode) can be added without breaking callers. `Option`
  return values make "no storage" impossible to ignore at a call site.
- **Default root `worlds`, relative.** Same directories as 0.14
  (`./worlds/world` and `worlds/world` resolve alike), so existing saves load
  without migration.
- **A resource, no plugin.** The game selects the world in one call,
  `insert_resource(WorldStorage::new(..))`. Each reading plugin calls
  `init_resource::<WorldStorage>()`, which does not overwrite a value
  inserted before it, and a value inserted after it replaces the default. No
  plugin copies the path at build time.
- **No storage is one switch for every plugin**, as the contract says
  "running without saving". Plugins that write files are already opt-in
  except `PlayerPlugin`; the switch also lets a test keep chunk persistence
  or settings in its composition without touching disk.

## Readers

| Reader | Before | After |
|---|---|---|
| `chunk_autosave_system` | `PersistenceConfig::save_dir` | `WorldStorage::chunks_dir()`; `None` → skip, chunk stays dirty |
| `chunk_request_system` (restore) | `save_dir` when `PersistenceConfig` present | `chunks_dir()` when `PersistenceConfig` present |
| `chunk_despawn_system` | `save_dir` | `chunks_dir()` |
| `load_spawn_on_startup` / `save_spawn_on_exit` | `WorldDataDir` | `world_dir()`; `None` → nothing |
| `load_settings_system` / `save_settings_system` | `SettingsFile` | `settings_file()`; `None` → nothing |
| `WorldManifestPlugin` | `WorldDataDir` | `world_dir()`; `None` → nothing |

The chunk systems take `Option<Res<WorldStorage>>`: an app that inserts
`PersistenceConfig` by hand without any reading plugin (some tests) falls back
to `WorldStorage::default()`, the same directory as before. One crate-private
helper, `chunk_dir(config, storage)`, holds that rule for the three systems.

`PersistenceConfig` keeps only `auto_save`; its presence still means "restore
saved chunks".

## System order

No change. The startup systems keep their sets and order
(`SettingsSystems::Load` after `load_world_config` and before `spawn_player`;
`load_spawn_on_startup` before `spawn_player`; the manifest in `PostStartup`).
They read `WorldStorage` instead of a resource inserted at build time, so a
`WorldStorage` inserted by a game `Startup` system would be too late for them;
the game inserts it while building the app, as it does other configuration.

## Generic types

`PersistencePlugin<V>` and `PlayerPlugin<V>` keep `new()` / `default()`.
`SettingsPlugin` becomes a unit struct (it had one field, the world name).
`WorldStorage` is not generic.

## Signatures widened

`try_load_chunk(coord, impl AsRef<Path>)`, `save_spawn_position(pos, impl AsRef<Path>)`,
`load_spawn_position(impl AsRef<Path>)`: a `&str` still works, a `PathBuf`
from `WorldStorage` no longer needs a lossy conversion.

## `WorldConfig`

`world_data_dir()` is removed (it hard-coded `./worlds`). `from_world_dir(name)`
becomes `from_storage(&WorldStorage)`. `world_name` stays: it is read from
`world.toml`, recorded in `world.json`, and examples use it to build their
`WorldStorage`; it no longer names a folder on its own.
