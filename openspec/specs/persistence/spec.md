# Persistence Specification

## Purpose

Define when chunk data is written to and read from disk by
`PersistencePlugin`, the generator pipeline and chunk unloading
(`src/world/persistence.rs`, `src/generator/systems.rs`,
`src/mesh/systems.rs`, `src/chunk/storage.rs`).

Source of truth: this file. Last updated by archive of `world-config-sections`, `world-storage`, `atomic-saves`, `voxel-edit-path` on 2026-12-14.

## Requirements

### Requirement: Unsaved-change tracking
A `Chunk<V>` MUST report through `is_dirty()` whether its voxels or state
bytes changed since it was created, generated, restored or last saved. A chunk
from `Chunk::new()` MUST be clean. `set` and `set_state` MUST mark the chunk
dirty when they change a stored value and MUST NOT when they write the value
already stored. `mark_clean()` and `mark_dirty()` MUST set the flag directly.
The voxel and state arrays MUST NOT be writable except through those methods.

#### Scenario: Editing marks the chunk
- GIVEN a clean chunk
- WHEN a voxel or a state byte is set to a different value
- THEN `is_dirty()` MUST return `true`

#### Scenario: Writing the same value
- GIVEN a clean chunk
- WHEN a voxel and a state byte are set to the values they already hold
- THEN `is_dirty()` MUST return `false`

### Requirement: Loaded chunks start clean

Chunks produced by the generator pipeline MUST be clean when they are attached
to their entity, whether they were generated or restored from disk.
`try_load_chunk` MUST return a clean chunk. The low-level `load_chunk` is not
part of this requirement.

#### Scenario: Generated chunk

- GIVEN a generator that fills voxels through `Chunk::set`
- WHEN the pipeline finishes loading a chunk with no saved file
- THEN the chunk MUST be clean

### Requirement: Autosave writes only unsaved changes

With `PersistenceConfig::auto_save` enabled, `chunk_autosave_system` MUST
write a chunk named by a `ChunkModified` message only when the chunk is dirty,
and MUST mark it clean after a successful write. A clean chunk MUST NOT be
written. When the write fails the chunk MUST stay dirty. With `auto_save`
disabled nothing MUST be written.

#### Scenario: Remesh-only notification

- GIVEN a loaded clean chunk
- WHEN `ChunkModified` is sent for it
- THEN no file MUST be written

#### Scenario: Edit then repeat notification

- GIVEN a loaded chunk edited through `set_voxel_at`
- WHEN autosave has written it and `ChunkModified` is sent again without a new edit
- THEN the chunk MUST NOT be written a second time

#### Scenario: Failed write

- GIVEN a dirty chunk and a save directory that cannot be created
- WHEN autosave runs
- THEN the chunk MUST remain dirty

### Requirement: Unload saves only unsaved changes

With `auto_save` enabled, `chunk_despawn_system` MUST save a chunk before
despawning it only when the chunk is dirty. This MUST include changes that
never produced a `ChunkModified` message, such as state-only edits. A clean
chunk MUST be despawned without writing a file.

#### Scenario: Unmodified terrain streams out

- GIVEN a loaded clean chunk
- WHEN it is unloaded
- THEN it MUST be despawned and no file MUST exist for it

#### Scenario: State-only edit streams out

- GIVEN a loaded chunk whose only change is a state byte
- WHEN it is unloaded
- THEN its file MUST contain the new state byte

### Requirement: Restore runs off the main thread

When a `GeneratorResource` and a `PersistenceConfig` exist,
`chunk_request_system` MUST NOT read chunk files itself. The background load
task MUST try the saved file first and MUST run the generator only when no
readable file exists. A saved chunk MUST win over the generator. A file that
cannot be read MUST fall back to the generator.

Without a `GeneratorResource`, a saved chunk MUST be restored and registered
in the same run of `chunk_request_system`, and a request with no saved file
MUST be skipped.

#### Scenario: Saved chunk with a generator

- GIVEN a saved chunk file and a registered generator
- WHEN `chunk_request_system` handles the load request
- THEN the chunk MUST NOT be registered in that run, and once the task
  completes the chunk MUST hold the saved data and the generator MUST NOT have
  been called

#### Scenario: Damaged file

- GIVEN a chunk file shorter than one chunk and a registered generator
- WHEN the chunk is loaded
- THEN the generator MUST produce it

### Requirement: Restoring does not rewrite

A chunk restored from disk MUST NOT be written back to disk until its data
changes.

#### Scenario: Restore then notification

- GIVEN a chunk restored from its file with `auto_save` enabled
- WHEN the `ChunkModified` message that triggers its first mesh is processed
- THEN its file MUST NOT be written

### Requirement: world.json is a read contract

`WorldManifestPlugin` MUST write `world.json` in `WorldStorage::world_dir()` in
`PostStartup` when the file does not exist, and MUST NOT overwrite an
existing one. The file MUST hold exactly `schema_version` (2),
`world_name`, `seed`, `spawn_position`, `load_distance`,
`unload_distance` and `asteroids`, taken from `WorldConfig`.
`WorldConfig::from_storage` MUST restore every one of those values, so a
world reopened from its manifest gets the same `WorldConfig` it was created
with. The plugin MUST be available without the `items` and `crafting`
features.

#### Scenario: Reopening a world restores its configuration

- GIVEN a `WorldConfig` with a non-default seed, spawn, distances and
  asteroid settings, whose manifest was written
- WHEN the manifest is read back and turned into a `WorldConfig`
- THEN every value MUST equal the one of the original `WorldConfig`

#### Scenario: Only the contract fields are written

- GIVEN a world directory without `world.json`
- WHEN the manifest is written
- THEN its top-level keys MUST be exactly `schema_version`, `world_name`,
  `seed`, `spawn_position`, `load_distance`, `unload_distance` and
  `asteroids`, and `schema_version` MUST be 2

#### Scenario: A version-1 manifest still reads

- GIVEN a `world.json` written with `schema_version` 1, holding the old
  palette, item, drop, recipe, audio, player and lighting fields and no
  `asteroids`
- WHEN it is read
- THEN the read MUST succeed, the old fields MUST be ignored and
  `asteroids` MUST take its defaults

### Requirement: world.toml has no presentation sections

`WorldConfig` MUST NOT have `lighting` or `skybox` fields. Lighting is
configured through `SceneLightingConfig` and the sky through
`SkyboxConfig`. A `world.toml` that still contains `[lighting]` or
`[skybox]` MUST parse, with those sections ignored and every other value
read as without them. The example configurations MUST NOT contain them.

#### Scenario: An old world.toml keeps parsing

- GIVEN a TOML text with `seed = 99`, an `[asteroids]` section, a
  `[lighting]` section and a `[skybox]` section
- WHEN it is parsed with `WorldConfig::from_toml_str`
- THEN parsing MUST succeed, `seed` MUST be 99 and `asteroids` MUST hold the
  section's values

#### Scenario: The example configurations have no presentation sections

- GIVEN `examples/basic_world.toml` and `examples/survival_terrain.toml`
- WHEN their text is inspected
- THEN neither MUST contain a `[lighting]` or `[skybox]` section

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

### Requirement: Saved files are replaced atomically

Every file the framework saves (chunk files, `player_data.json`,
`settings.json`, `world.json`, automation reports) MUST be written to a
temporary file in the same directory, synced, and then renamed over the
target. A failure before the rename MUST leave the previous file unchanged
and MUST remove the temporary file. A temporary file left behind by an
interrupted process MUST NOT change what is loaded. When the target already
exists as a regular file, its permissions SHOULD be kept.

#### Scenario: Interrupted write keeps the previous file

- GIVEN a saved file with content A
- WHEN a new save of content B fails after the temporary file was written
  and before the rename
- THEN the file MUST still hold A
- AND no temporary file MUST remain in the directory

#### Scenario: A leftover temporary file is ignored

- GIVEN a saved chunk file and, next to it, a temporary file left by a crash
- WHEN the chunk is loaded and then saved again
- THEN the load MUST return the saved chunk
- AND the new save MUST succeed and replace the chunk file

### Requirement: Chunk files carry a versioned header

`save_chunk` MUST start the file with the four bytes `VXCH` and the format
version byte `1`, followed by the voxel bytes, the state bytes and, when the
chunk has exposed faces, the `XFAC` section. `load_chunk` MUST read such
files, and MUST still read headerless files of `CHUNK_VOLUME`,
`2 * CHUNK_VOLUME` and longer lengths as before. A file that starts with
`VXCH` and whose length is not one of the headerless lengths (`CHUNK_VOLUME`,
`2 * CHUNK_VOLUME`, `3 * CHUNK_VOLUME + 4`) is a headed file: an unknown
version MUST be rejected with `InvalidData`, and one shorter than the header
plus voxel and state bytes with `UnexpectedEof`.

#### Scenario: New file round trip

- GIVEN a chunk with voxels, state bytes and exposed faces
- WHEN it is saved and loaded
- THEN the file MUST start with `VXCH` and version `1`
- AND the loaded chunk MUST equal the saved one

#### Scenario: Old files still load

- GIVEN headerless chunk files of the voxel-only, voxel-and-state and
  exposed-face layouts
- WHEN they are loaded
- THEN they MUST load as before

#### Scenario: Unknown version

- GIVEN a file with the `VXCH` magic and version `99`
- WHEN it is loaded
- THEN `load_chunk` MUST return an `InvalidData` error

### Requirement: Write errors are reported

`save_spawn_position` and `PersistedSettings::save_to` MUST return `std::io::Result<()>` with the error
of the failed step. Framework systems that save files MUST log failures
with the `tracing` macros that `bevy::log` re-exports (`warn!` or `error!`)
and MUST NOT print with `eprintln!`. The library MUST NOT require Bevy's
`bevy_log` feature for this.

#### Scenario: Settings cannot be written

- GIVEN a settings path whose parent is a regular file
- WHEN `PersistedSettings::save_to` is called
- THEN it MUST return an error
