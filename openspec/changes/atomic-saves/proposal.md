# Atomic saves, a versioned chunk header, logging through `bevy::log`

Issue #182 (audit of 2026-12-11, finding I4). `CONTRACT.md` section 8:
"Every saved file is written atomically, chunk files carry a versioned
header, and errors are logged through `bevy::log`" is **Pending (#182)**.

Today:

- Chunk files (`src/chunk/persistence.rs`), the spawn file
  (`src/player/persistence.rs`), the settings file (`src/settings.rs`) and
  the world manifest (`src/world/manifest.rs`) are written in place with
  `fs::write`: a crash mid-write leaves a truncated file. Only the inventory
  (`src/items/persistence.rs`) uses a temporary file and a rename.
- The settings writer discards write errors (`let _ = ...`), and
  `save_spawn_position` only prints them.
- A chunk file has no header: its layout is inferred from its length and an
  optional `XFAC` marker.
- About 25 non-test `eprintln!` calls bypass Bevy's log configuration.

Scope:

- One crate-private `atomic_write(path, bytes)` (temporary file in the same
  directory, written and synced, then renamed over the target). Chunk,
  spawn, settings, manifest and automation report writers use it. The
  inventory keeps its own writer, with its Windows ACL handling.
- New chunk files start with the magic `VXCH` and a format version byte
  (`1`). The reader still accepts the three headerless layouts. A file with
  the magic and an unknown version is an `InvalidData` error.
- Write errors are returned (owner's decision of 2026-12-13):
  `save_spawn_position` and `PersistedSettings::save_to` return `std::io::Result<()>`; framework
  systems that call writers log failures with `warn!` / `error!`.
- Every non-test `eprintln!` becomes `info!`, `warn!` or `error!` of the
  `tracing` crate, the macros `bevy::log` re-exports (owner's decision of
  2026-12-14: Bevy's `bevy_log` feature stays off in the library, since it
  would add `LogPlugin` to every game's `DefaultPlugins`). `tracing` becomes
  a regular dependency; the `tracing` feature only enables profiling spans.

Out of scope: where world data is stored and running without storing (#196),
moving `SaveSettingsRequest` (#180), changing the inventory writer.

Affected: new `src/atomic_write.rs`, `src/lib.rs`, `src/chunk/persistence.rs`,
`src/world/persistence.rs`, `src/world/manifest.rs`, `src/world/config.rs`,
`src/player/persistence.rs`, `src/settings.rs`, `src/render/material.rs`,
`src/automation/runtime.rs`, `scripts/check-determinism.sh`, `Cargo.toml`, README,
CHANGELOG, `CONTRACT.md`.

Consumer impact (breaking, 0.15.0):

- `save_spawn_position` and `PersistedSettings::save_to` return
  `io::Result<()>`; callers that ignored the unit value get an
  `unused_must_use` warning until they handle or discard the result.
- Chunk files written by 0.15 are 5 bytes longer and cannot be read by
  0.14 or older (they would load shifted). Older files still load in 0.15.
- Messages that went to stderr now go through Bevy's logger: a game without
  `LogPlugin` (or with a stricter filter) no longer sees them.

## Rollback

Reverting restores headerless writes. Chunk files already written with the
header would then be misread by the old reader; a rollback after release
needs either keeping the header-aware reader or deleting `worlds/*/chunk_*.bin`.
The other files keep their content format; only how they are written changes.
