# Design — atomic saves

## `atomic_write`

New private module `src/atomic_write.rs`, re-exported nowhere; the crate uses
`crate::atomic_write::atomic_write(path, bytes) -> io::Result<()>`.

1. The directory is `path.parent()` (`.` when empty). It is not created:
   callers already create it, and keeping that out makes the helper usable by
   #196 with its own directory rules.
2. The temporary file is `.{file name}.{pid}.{counter}.tmp`, opened with
   `create_new`. The counter is a process-wide `AtomicU64`, so two threads
   saving the same file (background chunk saves) never share a temporary.
   No OS randomness and no clock: the determinism guard stays clean, and the
   module is added to its reproducible paths.
3. Write all bytes, copy the permissions of an existing regular target,
   `sync_all`, then `fs::rename` over the target. On Unix `rename` is
   atomic; on Windows std's `rename` uses `MoveFileExW` with
   `MOVEFILE_REPLACE_EXISTING`, which replaces the file in one step.
4. Any error before or during the rename removes the temporary file and
   returns the error.

No new dependency: `tempfile` is optional (feature `items`) and the helper
must work with `--no-default-features`.

A private `atomic_write_with(path, bytes, before_rename)` takes a hook run
after the sync and before the rename; tests inject a failure there to
simulate an interrupted write. Production passes a no-op.

The inventory writer is unchanged: it already writes atomically and has
symlink, hard-link and Windows ACL rules that the generic helper does not
need. A symlinked chunk or settings file is replaced by a regular file
(the link itself is renamed over); this is documented, not handled.

## Chunk header

```text
[4 bytes]             "VXCH"
[1 byte]              format version, 1
[CHUNK_VOLUME bytes]  voxel bytes
[CHUNK_VOLUME bytes]  state bytes
optional: "XFAC" + CHUNK_VOLUME exposed-face bytes
```

Detection does not rely on the magic alone, because a headerless file's
first four voxel bytes could spell `VXCH`. Headed files are exactly
`5 + 2V` or `5 + 3V + 4` bytes long (V = `CHUNK_VOLUME` = 4096); headerless
files written by any version are `V`, `2V` or `3V + 4` bytes long. A file
is read as headed when it starts with `VXCH` and its length is none of the
three headerless lengths. A headed file with another version byte is
`InvalidData`; a headed file shorter than `5 + 2V` is `UnexpectedEof`, like
a headerless file shorter than `V` (the generator then regenerates the
chunk). Reading a cut headed file as headerless would shift every voxel by
five bytes, which is worse than regenerating.

The version byte is the only place future layout changes need; the reader
matches on it.

## Error reporting

- `save_spawn_position(pos, data_dir) -> io::Result<()>`. Nothing in the
  crate calls it today besides tests; the game handles the result.
- `PersistedSettings::save_to -> io::Result<()>` (`save` was removed by #196). The private
  `save_with_custom` returns `io::Result<()>` too, and
  `save_settings_system` logs a failure with `warn!`.
- `save_chunk_to_dir` logs with `error!` (it already returns `bool`).
- `write_world_manifest_system`: `info!` on success, `error!` on failure.

## Logging

`bevy::log::{info, warn, error}` exist only with Bevy's `bevy_log` feature,
which the library does not enable (the tests have it through the
dev-dependencies, so only `cargo doc` and consumers saw the gap). Enabling it
would add `LogPlugin` to `DefaultPlugins` in games that turned it off. Those
macros are re-exports of the `tracing` crate's, so the calls are written
`tracing::warn!(..)` and so on: same events, same `LogPlugin` subscriber and
filter. `tracing` stops being optional; the `tracing` feature keeps gating the
profiling spans only.

Every non-test `eprintln!` becomes one of these macros: failures to save
`error!`, unreadable or missing config files `warn!`, status lines (texture
array active, manifest written, automation script finished) `info!`, the
automation failure lines `error!`. Messages keep their text minus the
`voxel-framework:` / `[warn]` prefixes, since the log target already names
the crate.

## System order

No schedule changes.

## Generic types

None: the helper and the header are not generic; `save_chunk<V>` keeps its
signature.
