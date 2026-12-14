# Verify report — `trim-prelude`

Date: 2026-12-13. Branch `claude/issue-183-trim-prelude` from `origin/dev`
00c7896.

## Commands

| Command | Result |
|---|---|
| `cargo test --test prelude_surface` before the change | 1 failed: the 51 names were listed as still in the prelude; the 2 other tests passed |
| `cargo fmt --check` | ok |
| `cargo clippy --all-features --all-targets -- -D warnings` | ok (examples compiled with every feature) |
| `cargo clippy --no-default-features --all-targets -- -D warnings` | ok |
| `cargo doc --no-deps --all-features` | ok; one warning that was already there (`src/ui/hud.rs:1203`, redundant link target), not from this change |
| `cargo test --all-features --lib --tests` | 1070 unit, 21 integration (1 ignored), 3 prelude tests passed |
| `cargo test --no-default-features --lib --tests` | 770 unit, 21 integration (1 ignored), 3 prelude tests passed |
| `cargo test --all-features --doc -- --test-threads=1` | 185 passed, 3 ignored |

## Scenarios

| Scenario | Evidence |
|---|---|
| Internal helper is not in the prelude | `prelude_does_not_reexport_internal_helpers` |
| Game-facing API is still in the prelude | `prelude_keeps_the_game_facing_api`; every example still compiles through `prelude::*` (clippy `--all-targets`) |
| Helper reached by module path | `removed_names_stay_reachable` imports all 51 names by module path |
| Crate documentation (`profile_span!` hidden) | In the generated `target/doc/voxel_framework/index.html`, `profile_span` occurs 0 times; the prelude page no longer lists `sky_diamond_mesh` and still lists `tick_mining` |

## Not checked

- Nothing is drawn by this change, so no screenshots.
- `scripts/check-examples.sh` was not run: no example source changed
  (only `examples/basic_world.md`), and clippy `--all-targets` compiled them
  with every feature and with none.
- The README code blocks are not compiled by any test; the changed snippet
  (occlusion) was checked by reading it.
- MSRV 1.89 lane not run locally; the change only removes `use` items.
