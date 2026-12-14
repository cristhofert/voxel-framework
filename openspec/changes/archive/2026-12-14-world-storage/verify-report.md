# Verify report — `world-storage`

Date: 2026-12-14. Branch `claude/issue-196-world-storage`, from `origin/dev` 00c7896.

## Commands

| Command | Result |
|---|---|
| `cargo test --lib` before the implementation | did not compile: `WorldStorage`, `SettingsPlugin` (unit) and `PersistenceConfig { auto_save }` did not exist yet (the tests were written first) |
| `cargo test --all-features` | lib 1080 passed; `integration_tests` 21 passed, 1 ignored; doctests 185 passed, 3 ignored |
| `cargo test --no-default-features` | lib 778 passed; `integration_tests` 21 passed, 1 ignored; doctests 149 passed, 3 ignored |
| `cargo fmt --check` | ok |
| `cargo clippy --all-features --all-targets -- -D warnings` | ok |
| `cargo clippy --no-default-features --all-targets -- -D warnings` | ok |
| `cargo doc --no-deps --all-features` | ok; one warning about a redundant link target in `src/ui/hud.rs`, which was there before this change and is not touched by it |
| `scripts/check-examples.sh` | ok, every example with its `required-features` |

The first full run had two failing settings tests: they wrote a file into
`{temp}/w/` before the directory existed. The test helper now creates it.

## Scenarios

| Scenario | Test |
|---|---|
| persistence: Default storage | `world::storage::tests::the_default_is_the_world_named_world_under_worlds` |
| persistence: Root chosen by the game | `world::storage::tests::every_path_is_under_the_chosen_root` |
| persistence: No storage | `world::storage::tests::a_disabled_storage_has_no_path` |
| persistence: Storage inserted after the plugins | `player::tests::player_data_is_written_in_the_world_directory_of_the_storage` (inserted after `PlayerPlugin`); `world::persistence::tests::the_plugin_keeps_a_storage_inserted_before_it` and `the_plugin_initializes_the_default_storage` cover the other order and the default |
| persistence: Autosave under a chosen root | `world::persistence::tests::autosave_writes_modified_chunk_and_creates_missing_dirs` (and the other autosave tests, now under `{temp}/w/chunks`) |
| persistence: Autosave without storage | `world::persistence::tests::autosave_without_storage_writes_nothing_and_keeps_the_chunk_dirty` |
| persistence: restore and unload follow the storage | `generator::systems::tests::*` and `mesh::systems::tests::unload_*` (now under `{temp}/w/chunks`); `integration_tests` full chunk lifecycle |
| persistence: Manifest without storage | `world::config::tests::from_storage_without_storage_is_the_default`; `from_storage_without_a_manifest_keeps_the_world_name` |
| player: First run under a chosen root | `player::tests::player_data_is_written_in_the_world_directory_of_the_storage` |
| player: Saved spawn under a chosen root | `player::tests::a_saved_spawn_is_read_from_the_world_directory_of_the_storage` |
| player: Running without storage | `player::tests::without_storage_the_player_reads_and_writes_no_file` |
| ui: Settings under a chosen root | `settings::tests::settings_are_saved_in_the_world_directory_of_the_storage` (and every settings test, now under `{temp}/w`) |
| ui: Settings without storage | `settings::tests::without_storage_no_file_is_read_or_written` |

## Not checked

- Nothing drawn changes, so no screenshots were taken.
- The examples `basic_world` and `survival_terrain` were type-checked, not run: that
  they still save into `worlds/<name>/` follows from `WorldStorage::new("worlds", name)`
  and the unchanged layout, not from a run.
- "Nothing is written" with a disabled storage is shown for the directory the
  test chose before switching to disabled, and by the chunk staying dirty;
  a disabled storage has no path to watch, so writes elsewhere are excluded
  by the code (every reader returns early on `None`), not by a test.
- The manifest plugin with a disabled storage is not run in a test; its
  system returns before calling `write_manifest_system`.
- MSRV 1.89 lane was not run locally (CI runs it).
