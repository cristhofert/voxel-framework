# Design: one atomic writer

## `atomic_write(path, bytes)`

```
target = resolve(path)      // final symlink followed; checks below
temp   = .{name}.{pid}.{n}.tmp next to target (create_new)
write bytes, copy target permissions if it exists, sync
rename temp -> target       // on error: temp removed
```

`resolve` is the inventory's `prepare_target` without the directory
creation:

1. `symlink_metadata(path)`. Not found: the target is `path`, a new file.
2. A symlink is resolved: `fs::canonicalize` on Unix; on Windows the link
   text joined onto the link's directory and normalized lexically
   (`lexically_normalize_windows`, moved unchanged with its tests), because
   canonical paths and in-kernel resolution through a relative link fail
   with `ERROR_INVALID_NAME` on runners whose `%TEMP%` holds an 8.3 short
   name. A dangling link fails here (`NotFound`).
3. `metadata(target)`: not a regular file → `InvalidInput`; read-only →
   `PermissionDenied`; Unix `nlink > 1` → `InvalidInput`.
4. A write-only open of the target (no truncation), closed at once, so a
   file the process cannot write fails before any temporary file exists.

The temporary file lives in the target's directory, so the rename never
crosses a filesystem and a symlinked save never turns into a regular file.
New files are created by `OpenOptions::create_new`: default permissions.

`atomic_write_with(path, bytes, before_rename)` stays the test hook.

`resolved_link_target` is `pub(crate)` for the inventory loaders, which read
through the same resolution (unchanged behavior).

## Rename on Windows

The inventory writer needed a hand-written `FileRenameInfoEx` fallback
because `tempfile::persist` calls `MoveFileExW`, which concurrent writers
make fail with access denied. `std::fs::rename` does the same itself: when
`MoveFileExW` fails with `ERROR_ACCESS_DENIED` it retries with
`SetFileInformationByHandle(FileRenameInfoEx)` and POSIX semantics (read in
the standard library source of the toolchains this crate supports), so the
fallback is no longer needed. The concurrent-writer
test runs on the Windows job to show it.

## Inventory

`write_json_atomically(json, path)` = `create_dir_all(parent)` +
`atomic_write`. Removed: `AtomicWriteOps`, `FileWriteOps`,
`private_tempfile`, `prepare_target`, `windows_private` and their tests
(failure injection, private permissions, DACL). Kept, through
`save_inventory`: read-only and directory rejection, socket and hard-link
rejection, symlink through a relative link, dangling link, concurrent
writers.

## Tests in `atomic_write`

Added next to the existing ones: symlink followed and kept (also when the
write fails before the rename), dangling link rejected, read-only and
directory rejected, hard link rejected (Unix), a new file has the
permissions of `fs::write`, concurrent writers leave one whole file, the
two lexical-normalization tests (Windows).

## CI

The step of the job "Windows inventory persistence (items only)" runs
`items::persistence::tests` and `atomic_write::tests`. The job name is kept:
`docs/releasing.md` cites it. The MSRV filters of `scripts/ci-local.sh`
and `scripts/release-preflight.sh` also run `atomic_write::tests`.

## Documents

`CONTRACT.md` §8 (one writer, default permissions), README "Inventory
persistence", the inventory module doc and the rustdoc of `save_inventory`,
`docs/releasing.md` (no optional `tempfile` any more), CHANGELOG
`[Unreleased]` (Changed, Removed). `AUDIT.md` stays a snapshot.
