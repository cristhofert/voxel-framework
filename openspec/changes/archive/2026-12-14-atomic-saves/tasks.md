# Tasks

## Core

- [x] 1. Failing tests: interrupted write keeps the old file and removes the temporary; leftover temporary ignored; headed chunk round trip; old layouts load; unknown version rejected; settings write error returned.
- [x] 2. `src/atomic_write.rs` and the chunk header in `save_chunk` / `load_chunk`.
- [x] 3. Use `atomic_write` in the chunk, spawn, settings, manifest and automation writers; return `io::Result` from `save_spawn_position` and `PersistedSettings::save_to`.

## Logging

- [x] 4. Replace every non-test `eprintln!` with `bevy::log`; update docs that name `eprintln!`.

## Docs and checks

- [x] 5. Determinism guard paths, README, CHANGELOG, `CONTRACT.md` section 8.
- [x] 6. fmt, both clippy lanes, `cargo doc`, tests in both feature sets, doctests of touched modules; `verify-report.md`.
