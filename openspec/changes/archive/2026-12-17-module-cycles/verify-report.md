# Verify report: `module-cycles`

Run on 2026-12-17 in the worktree of the change, with the shared target
directory, after touching every source file.

## Commands

| Command | Result |
|---|---|
| `cargo fmt --check` | pass |
| `cargo clippy --all-features --all-targets -- -D warnings` | pass |
| `cargo clippy --no-default-features --all-targets -- -D warnings` | pass |
| `scripts/check-examples.sh` | pass |
| `cargo test --all-features --lib --tests` | lib 1,215; `doc_snippet_sync` 2; `headless` 5; `integration_tests` 21 (+1 ignored); `module_cycles` 4; `prelude_surface` 4 — all pass |
| `cargo test --lib --tests` (default features) | lib 1,151 and the same integration tests — all pass |
| `cargo test --no-default-features --lib --tests` | lib 660; `integration_tests` 18 (+1 ignored); the others as above — all pass |
| `cargo test --no-default-features --doc -- --test-threads=1` | 128 passed, 3 ignored |
| `cargo test --all-features --doc -- --test-threads=1` | 201 passed, 3 ignored |
| `RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --all-features` | pass, after one fix (below) |

The library test counts are the same as on `dev` before the change (1,215 /
1,151 / 660): no test was lost, the tests stayed in their modules and reach
the moved types through the re-exports.

## Scenarios

| Scenario | Evidence |
|---|---|
| New cycle | `module_cycles::cycle_detection_finds_a_two_module_cycle` (unchanged) passes; with `KNOWN_CYCLE_EDGES` empty, `no_new_cycles_between_top_level_modules` now fails on any edge on a cycle. |
| The cycles of the issue | `module_cycles::removed_edges_stay_removed` passes. |
| No module cycles (empty baseline) | `no_new_cycles_between_top_level_modules` passes with `KNOWN_CYCLE_EDGES = &[]`. |
| Moved types keep their paths | `prelude_surface::types_moved_to_break_cycles_keep_their_paths` compares the `TypeId` of each moved type at its old module path with the prelude or another old path (and the `ItemType` bound at both paths, with `items`); passes in the three lanes. The examples and doctests, which use the old paths, compile unchanged. |

## Found while verifying

The first `cargo doc` failed on a link in the moved `ItemType` doc
(`[Resource]`, which the old module imported through `bevy::prelude`). It
now points to `bevy::prelude::Resource`; `cargo doc` passes.

## Not checked

- An external game: the old paths are covered by the test above and by the
  examples, not by a crate outside the repository.
- Rustdoc output was not inspected page by page; re-exports of items from a
  private module are inlined by rustdoc at the public path.
- The MSRV lane (Rust 1.89.0) was not run locally; no new language feature
  is used.
