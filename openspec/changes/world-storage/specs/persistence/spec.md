# Persistence — delta for `world-storage`

Adds requirements for choosing where a world is stored, and for running
without storage, to the `persistence` capability. Existing requirements are
unchanged; where they say "the save directory" it is now
`WorldStorage::chunks_dir()`.

### Requirement: One place chooses the world storage
The `WorldStorage` resource MUST be the only value that decides where world
files are read and written. It MUST hold either a root directory and a world
name, or no storage. Its default MUST be the root `worlds` and the world
`world`. For a root `R` and world `W`, the world directory MUST be `R/W`, the
chunk directory `R/W/chunks`, the settings file `R/W/settings.json`. With no
storage every one of these MUST be `None`.

#### Scenario: Default storage
- GIVEN `WorldStorage::default()`
- WHEN its world directory is read
- THEN it MUST equal `worlds/world`

#### Scenario: Root chosen by the game
- GIVEN `WorldStorage::new("/data/saves", "alpha")`
- WHEN its chunk directory and settings file are read
- THEN they MUST equal `/data/saves/alpha/chunks` and `/data/saves/alpha/settings.json`

#### Scenario: No storage
- GIVEN `WorldStorage::disabled()`
- WHEN its world directory, chunk directory and settings file are read
- THEN each MUST be `None`

### Requirement: Plugins read the storage when they use it
`PersistencePlugin`, `PlayerPlugin`, `SettingsPlugin` and
`WorldManifestPlugin` MUST initialize the default `WorldStorage` when none is
present and MUST NOT overwrite one the game inserted. They MUST read the
resource when they read or write a file, so a `WorldStorage` inserted before
or after the plugins is the one used.

#### Scenario: Storage inserted after the plugins
- GIVEN an app with `PersistencePlugin` and `PlayerPlugin`, and then `WorldStorage::new(temp, "w")` inserted
- WHEN startup runs
- THEN `player_data.json` MUST be written under `temp/w`

### Requirement: Chunks follow the storage
Chunks MUST be restored from and saved to `WorldStorage::chunks_dir()` while
`PersistenceConfig` is present. With no storage, no chunk MUST be read or
written, and a modified chunk MUST stay marked as having unsaved changes.

#### Scenario: Autosave under a chosen root
- GIVEN `WorldStorage::new(temp, "w")`, `PersistenceConfig` with auto-save, and a modified chunk
- WHEN `ChunkModified` is processed
- THEN the chunk file MUST exist under `temp/w/chunks`

#### Scenario: Autosave without storage
- GIVEN `WorldStorage::disabled()`, `PersistenceConfig` with auto-save, and a modified chunk
- WHEN `ChunkModified` is processed
- THEN no file MUST be written and the chunk MUST still be dirty

### Requirement: The manifest follows the storage
`WorldManifestPlugin` MUST write `world.json` in `WorldStorage::world_dir()`
and MUST write nothing with no storage. `WorldConfig::from_storage` MUST read
the manifest of that directory and return the defaults with no storage.

#### Scenario: Manifest without storage
- GIVEN `WorldStorage::disabled()`
- WHEN `WorldConfig::from_storage` is called
- THEN it MUST return the default configuration
