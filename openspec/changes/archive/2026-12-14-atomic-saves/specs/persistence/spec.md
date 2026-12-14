# Persistence — delta for `atomic-saves`

Adds requirements for atomic writes, the chunk file header and error
reporting to the `persistence` capability. Existing requirements are
unchanged.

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
