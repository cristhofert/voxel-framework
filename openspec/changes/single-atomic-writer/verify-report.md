# Verify report: single-atomic-writer

Date: 2026-12-17. Linux, shared target directory, sources touched before the
run (`scratchpad/verify-writer.sh`).

## Checks

| Check | Result |
|---|---|
| `cargo test --all-features --test doc_snippet_sync` | pass |
| `cargo fmt --check` | pass |
| clippy, all features, all targets, `-D warnings` | pass |
| clippy, no default features, all targets | pass (after marking `read_target` as unused without `items`) |
| clippy, `items` only, lib and tests | pass |
| `scripts/check-examples.sh` | pass |
| Rust 1.89.0: `atomic_write::tests`, `items::persistence::tests` (`items,crafting`) | pass |
| tests, all features | lib 1219 (was 1215); integration suites unchanged |
| tests, default features | lib 1155 (was 1151) |
| tests, no default features | lib 666 (was 660) |
| doctests, no default features / all features | 128 / 201 |
| `cargo doc --no-deps --all-features`, `-D warnings` | pass |

The lib counts match the change: on Linux the inventory lost three tests
(failure injection, permission order through the injected adapter, private
Unix permissions) and gained one (default permissions); `atomic_write`
gained six, which run with and without `items`.

## Scenarios

| Scenario | Evidence |
|---|---|
| Interrupted write keeps the previous file | `atomic_write::tests::interrupted_write_keeps_the_previous_file` (unchanged) |
| A leftover temporary file is ignored | existing chunk persistence tests (unchanged) |
| A symlinked save is updated through the link | `atomic_write::tests::a_symlinked_target_is_replaced_through_the_link` (relative link, temporary file seen in `targets/`, failure before the rename keeps the old bytes); `items::persistence::tests::final_symlink_is_preserved_and_the_target_replaced` |
| A target that cannot be replaced safely is rejected | `read_only_and_directory_targets_are_rejected_unchanged`, `a_hard_linked_target_is_rejected_unchanged`, `a_dangling_link_is_rejected_and_not_followed` (atomic_write); the inventory's read-only/directory, socket/hard-link and dangling-link tests through `save_inventory` |
| A new file is not private | `atomic_write::tests::a_new_file_gets_default_permissions`, `items::persistence::tests::a_new_save_gets_default_permissions` (same mode as `fs::write` in the same directory) |
| Inventory P1: errors before filesystem changes, layout, concurrency | the inventory tests kept unchanged (invalid source, byte aliases, concurrent writers) |

## Not checked

- **Windows.** No Windows target is installed here: the `cfg(windows)` code
  (lexical link resolution, its two tests, the symlink test helper) and the
  claim that `std::fs::rename` handles concurrent replacement were not
  compiled or run locally. The CI job "Windows inventory persistence (items
  only)" now runs `atomic_write::tests` and `items::persistence::tests`,
  including both concurrent-writer tests; it is the evidence.
- Write and sync failures are no longer injected separately: `atomic_write`
  removes the temporary file on any error, and only the failure before the
  rename is simulated.
- No game was run; the chunk, player, settings and manifest saves are covered
  by their existing tests only.
