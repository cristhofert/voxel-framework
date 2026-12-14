# Design — one voxel edit path

## Module

`src/world/voxel_edits.rs` holds the path. One private core does the work
for one voxel and collects the chunk coordinates to notify; the public
functions flush the collection as `ChunkModified` messages:

```text
apply(world_voxel, voxel, manager, chunks, &mut touched) -> Option<V>
  chunk not loaded          -> None
  old == voxel              -> Some(old), nothing written
  Chunk::set                (marks dirty)
  touched += chunk
  record_voxel_edit(..., &mut touched)   (neighbour chunks whose record changed)
  touched += loaded neighbour chunks whose border the voxel touches
  -> Some(old)

edit_voxel  = apply + flush
edit_voxels = apply for each + one flush
VoxelEdits::{set, set_many} = the same with the param's own fields
```

`touched` is a `Vec<IVec3>` deduplicated on insertion, so the messages keep
a deterministic order (the voxel's chunk first, then neighbours in a fixed
face order) without hashing. Batches touch few chunks, so the linear check
is cheap.

## Decisions

- **Pure functions plus a `SystemParam`.** Mining and placement are pure
  functions that receive `&mut Query<&mut Chunk<V>>` and
  `&mut MessageWriter<ChunkModified>`; they call `edit_voxel` with what they
  hold, so their signatures do not change. Games get `VoxelEdits<V>`
  (`Res<ChunkManager>`, `Query<&mut Chunk<V>>`,
  `MessageWriter<ChunkModified>`), which they cannot combine with a second
  `Query<&mut Chunk<V>>` in the same system — the same rule as any Bevy
  query; `VoxelEdits::get` covers reads.
- **World-voxel addressing.** One `IVec3` per voxel covers chunk borders
  without the caller splitting coordinates. `tick_mining` and
  `try_place_voxel` keep their `(chunk, local)` parameters and convert.
- **Border neighbours are notified by the path.** Mining and placement did
  it themselves; `set_voxel_at` did not, so a border edit through it left
  the neighbour's culled face stale. Only loaded neighbours are notified:
  a `ChunkModified` for an unloaded coordinate does nothing downstream.
- **No-op writes send nothing.** Writing the stored value is not an edit:
  the chunk stays clean (as `Chunk::set` already does) and nothing is
  remeshed.
- **`record_voxel_edit` becomes `pub(crate)`** (owner's choice) and takes the
  `touched` collection instead of the writer, so a batch can notify once.
- **`Chunk::states` becomes private.** No code outside `storage.rs` writes
  it; persistence goes through `get_state` / `set_state`.
- **`Chunk::set` stays public**: generators and tests build chunks before
  there is a world. Its documentation names it as bypassing the edit path
  on a loaded chunk.

## System order

No system, schedule label or plugin changes. The path writes the same
`ChunkModified` messages that the callers wrote before, in the frame of the
edit.

## Generics

`VoxelEdits<'w, 's, V: VoxelType>` derives `SystemParam`; `V` appears in the
query, so no `PhantomData` is needed. No new trait.
