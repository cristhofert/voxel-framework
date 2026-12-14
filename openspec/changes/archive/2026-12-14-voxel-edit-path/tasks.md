# Tasks — one voxel edit path

## Core

1. [x] Failing tests for `edit_voxel`, `edit_voxels` and `VoxelEdits` (remesh, dirty, record, border, same value, unloaded, batch once).
2. [x] `src/world/voxel_edits.rs`: core, `edit_voxel`, `edit_voxels`, `VoxelEdits`; export from `world` and the prelude.
3. [x] `record_voxel_edit` crate-private, collecting coordinates; out of the prelude.
4. [x] `Chunk::states` private; `Chunk::set` documents the bypass.

## Routing

5. [x] `set_voxel_at`, `tick_mining`, the 2×2 patch (`break_voxel`) and `try_place_voxel` through the path; drop their own border notifications.
6. [x] Test that `set_voxel_at` notifies the border neighbour.

## Docs

7. [x] README (persistence and exposed-faces sections, new "Editing voxels" text), CHANGELOG, `CONTRACT.md` rule status, `docs/multiplayer-readiness.md`.

## Verify

8. [x] fmt, clippy (both lanes), doc, tests (all features, no default features), doctests of touched modules; `verify-report.md`.
