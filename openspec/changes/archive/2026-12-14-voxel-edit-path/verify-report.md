# Verify report — one voxel edit path

## Commands (2026-12-14, local)

| Command | Result |
|---|---|
| `cargo fmt --check` | ok |
| `cargo clippy --all-features --all-targets -- -D warnings` | ok |
| `cargo clippy --no-default-features --all-targets -- -D warnings` | ok |
| `cargo doc --no-deps --all-features` | ok; one pre-existing warning in `src/ui/hud.rs`, not from this change |
| `cargo test --all-features` | 1288 passed, 0 failed |
| `cargo test --no-default-features` | 952 passed, 0 failed |
| `cargo test --doc --all-features world:: -- --test-threads=1` | 44 passed |
| `cargo test --doc --all-features chunk:: -- --test-threads=1` | 3 passed |

The new tests were first run against `todo!()` stubs: 8 of 9 failed
(`split_handles_negative_coordinates` passed), then all passed.

## Scenarios

| Scenario | Test |
|---|---|
| A write is remeshed, saved and recorded | `world::voxel_edits::tests::a_write_is_remeshed_saved_and_recorded` |
| Border voxel | `a_border_voxel_remeshes_the_loaded_neighbour`, `a_border_fill_remeshes_the_neighbour_without_a_record` |
| Same value | `writing_the_stored_value_changes_nothing`, `voxel_ops::tests::writing_the_stored_value_sends_nothing` |
| Unloaded chunk | `an_unloaded_chunk_is_skipped` |
| Many voxels in one chunk | `a_batch_notifies_each_chunk_once`, `a_batch_counts_only_changed_and_loaded_voxels` |
| set_voxel_at goes through the path | `voxel_ops::tests::a_border_write_remeshes_the_loaded_neighbour` |
| Pure function is the same path | `the_pure_function_is_the_same_path` |
| Placement notifies loaded border neighbours | `placement::tests::border_placement_remeshes_touching_loaded_neighbors` |
| Persistence / exposed-faces requirements | existing tests in `chunk::storage`, `world::exposed_faces`, `world::persistence` still pass |

`record_voxel_edit` not public and `Chunk::states` private: enforced by the
compiler (no public path left).

## Not checked

- Nothing drawn changed in this PR; no automation screenshots were taken.
  Mining and placement in a running example (`survival_terrain`, `mouse_input.json`)
  were not run, so the end-to-end remesh is covered by unit tests only.
- `scripts/check-examples.sh` and the MSRV lane were not run locally
  (examples were not changed; clippy `--all-targets` compiled them).
