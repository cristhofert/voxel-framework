# Tasks: remove the module cycles

1. [x] `chunk_pipeline`: move `GeneratorSystems`, `MeshSystems`,
   `PendingChunkMeshes`; re-export; update `world`, `mesh`, `generator`.
2. [x] `ATTRIBUTE_TEXTURE_LAYER` to `render::material`; `mesh` re-exports.
3. [x] `sfx_request`: move `SfxEvent`, `SfxRequest`, `PitchedSfxRequest`;
   `audio` re-exports; `items::drops` and `player` import from it.
4. [x] `voxel_events`: move `VoxelBroken`, `VoxelPlaced`; `interaction`
   re-exports at its three paths; `items::drops` imports from it.
5. [x] `item_type`: move `ItemType`, `DefaultItem`; `items::inventory`
   re-exports; `content` imports from it.
6. [x] Empty `KNOWN_CYCLE_EDGES`; the test passes with no baseline.
7. [x] Old-path test in `tests/prelude_surface.rs`.
8. [x] CONTRACT §10, CONTRIBUTING module map, CHANGELOG.
9. [x] Verify: fmt, both clippy lanes, `check-examples.sh`, tests in the
   all-features / default / no-default lanes, doctests no-default and
   all-features, `cargo doc --all-features` with `-D warnings`;
   `verify-report.md`.
