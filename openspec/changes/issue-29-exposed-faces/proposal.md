# Record which voxel faces were exposed by mining

Request #29: nothing tells a face of the generated surface from one
uncovered by an edit during play. A game wants a weathered original surface
and a fresh look on mined faces.

Decision by the user (2026-12-02): the record is saved to disk with the
chunk.

Scope:

- Per-chunk record, one bit per face of each voxel: `Chunk::exposed_faces`
  and its setters.
- `record_voxel_edit`, called by `set_voxel_at`, `tick_mining`, the mining
  input adapter and `try_place_voxel`.
- `ATTRIBUTE_FACE_EXPOSED` vertex attribute on every terrain mesh; exposed
  and original faces do not merge.
- Optional `XFAC` section at the end of the chunk file.
- Out of scope: any look for fresh faces (no shader or material change);
  expiry or weathering over time; faces of placed voxels; recording edits
  made with `Chunk::set` directly; marking neighbors in chunks that are not
  loaded; a file header or version field.

Consumer impact: terrain meshes carry one more vertex attribute (built-in
materials ignore it). `set_voxel_at` can write one more `ChunkModified`.
Chunk files of edited chunks can be 4 100 bytes longer; older files load
unchanged and older readers ignore the section.

Affected modules: `src/chunk/storage.rs`, `src/chunk/persistence.rs`,
`src/world/exposed_faces.rs` (new), `src/world/mining.rs`,
`src/world/placement.rs`, `src/world/voxel_ops.rs`, `src/world/mod.rs`,
`src/mesh/greedy.rs`, `src/mesh/mod.rs`, `src/prelude.rs`.

Rollback: revert the change. Files written with the section still load in
the previous version, which ignores it.
