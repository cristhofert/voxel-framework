# One voxel edit path

Closes #208 (audit finding I5, split out of #183). `CONTRACT.md` section 2
names the rule "every voxel edit goes through one API that marks the chunk
dirty, records the edit and notifies meshing" as **Pending**: today the
write (`Chunk::set`), the exposed-face record (`record_voxel_edit`) and the
remesh (`ChunkModified`, plus the touching border neighbours) are separate
steps that `set_voxel_at`, `tick_mining`, the mining 2×2 patch and
`try_place_voxel` each repeat, and that a game must remember. `Chunk::states`
is a public field, so a write to it is not even saved.

## Scope (owner's decision of 2026-12-13)

- New entry point in `src/world/voxel_edits.rs`, for one voxel and for a
  batch, addressed by world-voxel coordinate:
  - `edit_voxel(world_voxel, voxel, manager, chunks, modified) -> Option<V>`
    and `edit_voxels(edits, manager, chunks, modified) -> usize`, pure
    functions like the rest of `world` (mining and placement call them with
    the query they already hold);
  - `VoxelEdits<V>`, a `SystemParam` bundling the chunk registry, the chunk
    query and the `ChunkModified` writer, with `get`, `set` and `set_many`,
    for game systems.
  Each changed voxel is written, the chunk is marked dirty, the exposed-face
  record is updated and `ChunkModified` is sent for the chunk and for every
  neighbour chunk whose border touches the voxel. Writing the value already
  stored changes nothing and sends nothing. A batch sends each
  `ChunkModified` once.
- `set_voxel_at`, `tick_mining`, the mining input adapter's 2×2 patch and
  `try_place_voxel` go through the entry point.
- Enforcement (owner's choice "hide the record step"):
  - `record_voxel_edit` becomes crate-private and leaves the prelude: the
    entry point is the only public way to record an edit.
  - `Chunk::states` becomes private; `get_state` / `set_state` remain.
  - `Chunk::set` stays public (generators and chunk construction have no
    world) and is documented as bypassing the edit path on a loaded chunk.
  - `set_exposed_faces` / `clear_exposed_faces` stay public (not chosen).
- `CONTRACT.md`: the rule becomes **Holds**, with `Chunk::set` on a loaded
  chunk named as the documented bypass.

Out of scope: state-byte edits through the entry point (`set_state_at` is
unchanged), the mining input adapter's input handling (#173), the prelude
trim (#183), the chunk file header (#182).

## Affected modules

`src/world/voxel_edits.rs` (new), `src/world/mod.rs`,
`src/world/voxel_ops.rs`, `src/world/mining.rs`, `src/world/placement.rs`,
`src/world/exposed_faces.rs`, `src/chunk/storage.rs`, `src/prelude.rs`,
README, CHANGELOG, `CONTRACT.md`, `docs/multiplayer-readiness.md`.

## Consumer impact (breaking, 0.15.0)

- `record_voxel_edit` is no longer public. A game that wrote with
  `Chunk::set` and then called it uses `edit_voxel` / `VoxelEdits` instead.
- `Chunk::states` is no longer public: use `get_state` / `set_state`.
- `set_voxel_at` no longer sends `ChunkModified` when the voxel already held
  the value, and now also sends it for the touching border neighbours, like
  mining and placement already did.
- New public API: `edit_voxel`, `edit_voxels`, `VoxelEdits`.

## Migration

```rust
// Before
let old = chunk.get(x, y, z);
chunk.set(x, y, z, voxel);
modified.write(ChunkModified(coord));
record_voxel_edit(coord, (x, y, z), old, voxel, &manager, &mut chunks, &mut modified);

// After
fn my_system(mut edits: VoxelEdits<MyVoxel>) {
    edits.set(IVec3::new(12, 40, -3), MyVoxel::Stone);
}
```

Rollback: revert the PR. No persistence format changes.
