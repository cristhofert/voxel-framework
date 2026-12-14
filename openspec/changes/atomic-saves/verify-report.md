# Verify report — atomic-saves

Date: 2026-12-14. Worktree `issue-182`, branch `claude/issue-182-atomic-saves`
on `origin/dev` 00c7896. The target directory is shared with other
worktrees: sources were touched before every cargo run and the test counts
checked (one early run reused another worktree's binary and was discarded).

## Red phase

- With the API tests written and the old signatures: 6 compile errors
  (`save_spawn_position`, `save_to` returned `()`).
- With the new signatures and a non-atomic `atomic_write` stub (plain
  `fs::write`, no header): 8 failures —
  `atomic_write::tests::interrupted_write_keeps_the_previous_file` and the
  seven header/length tests in `chunk::persistence`.

## Commands (after the implementation)

| Command | Result |
|---|---|
| `cargo fmt --check` | ok |
| `scripts/check-determinism.sh` (now also scans `src/atomic_write.rs`) | passed |
| `cargo clippy --all-features --all-targets -- -D warnings` | ok (exit 0) |
| `cargo clippy --no-default-features --all-targets -- -D warnings` | ok (exit 0) |
| `cargo doc --no-deps --all-features` | ok; one pre-existing warning in `src/ui/hud.rs:1203` |
| `cargo test --all-features --lib --tests` | 1082 lib + 21 integration passed (1 ignored) |
| `cargo test --no-default-features --lib --tests` | 782 lib + 21 integration passed (1 ignored) |
| `cargo test --all-features --doc <m> -- --test-threads=1` for `chunk::persistence`, `player::persistence`, `settings`, `world::voxel_ops`, `world::persistence`, `world::manifest` | all passed |

`cargo doc --no-deps --no-default-features` fails on three links in
`src/world/input.rs` to feature-gated items; that file is untouched and CI
documents with `--all-features` only.

## Scenarios

| Scenario | Test |
|---|---|
| Interrupted write keeps the previous file | `atomic_write::tests::interrupted_write_keeps_the_previous_file` |
| A leftover temporary file is ignored | `chunk::persistence::tests::a_leftover_temporary_file_does_not_change_the_saved_chunk` |
| New file round trip | `chunk::persistence::tests::new_files_start_with_the_magic_and_version`, `exposed_faces_round_trip`, `state_bytes_round_trip` |
| Old files still load | `headerless_files_of_every_older_layout_still_load`, `legacy_voxel_only_file_loads_with_zero_state`, `a_headerless_file_that_starts_like_the_magic_still_loads`, integration `generator_plugin_restores_persisted_chunk_instead_of_generating` |
| Unknown version | `an_unknown_version_is_rejected`; cut headed file: `a_cut_headed_file_is_rejected` |
| Settings cannot be written | `settings::tests::a_settings_file_that_cannot_be_written_is_an_error`; spawn: `player::persistence::tests::save_into_an_unwritable_location_returns_the_error` |

Also: `atomic_write` keeps permissions (`keeps_the_permissions_of_the_previous_file`,
Unix), fails without a directory and leaves nothing behind
(`a_missing_directory_is_an_error`).

## Not checked

- Windows: `fs::rename` replacing an existing file is relied on from std's
  documented behavior (`MoveFileExW` with `MOVEFILE_REPLACE_EXISTING`); it
  runs only in the Windows CI lane, not locally.
- A real power cut: the directory is not fsynced after the rename, so the
  rename itself may be lost on power loss (the old file then remains, never
  a truncated one).
- Log output was not looked at in a running game; nothing drawn changed,
  so no screenshots.

## After the rebase on the merge chain (2026-12-14)

Rebased onto `claude/issue-196-world-storage` (#196's `WorldStorage`,
#183's prelude). `PersistedSettings::save` no longer exists, so only
`save_to` returns `io::Result`; `save_spawn_position` keeps #196's
`impl AsRef<Path>`. Re-run: fmt, determinism guard, both clippy lanes,
`cargo doc --all-features`, `scripts/check-examples.sh` all ok; tests all
features 1140 lib + 5 + 21 + 3, no default features 827 + 5 + 21 + 3, all
passed; doctests of the touched modules passed.
