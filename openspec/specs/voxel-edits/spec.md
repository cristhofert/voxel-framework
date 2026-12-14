# Voxel Edits Specification

## Purpose

Define the single path for editing voxels of loaded chunks
(`src/world/voxel_edits.rs`).

Source of truth: this file. Last updated by archive of `voxel-edit-path` on 2026-12-14.

## Requirements

### Requirement: One entry point
The framework MUST provide `edit_voxel` (one voxel), `edit_voxels` (a batch)
and the `VoxelEdits<V>` system parameter (`set`, `set_many`), addressed by
world-voxel coordinate. For each voxel whose value changes, the entry point
MUST write it, leave the chunk dirty, update the exposed-face record as the
`exposed-faces` capability describes, and write `ChunkModified` for the
voxel's chunk and for every neighbour chunk whose border the voxel touches.

#### Scenario: A write is remeshed, saved and recorded
- GIVEN a clean loaded chunk with a flat floor
- WHEN a floor voxel is set to air through the entry point
- THEN the voxel MUST be air, the chunk MUST be dirty, the voxel below MUST have its +Y face recorded and `ChunkModified` MUST be written for the chunk

#### Scenario: Border voxel
- GIVEN two loaded chunks side by side
- WHEN the voxel at local x = 0 of the right chunk is edited
- THEN `ChunkModified` MUST be written for both chunks

### Requirement: Unchanged and unloaded
Writing the value already stored MUST change nothing and write no message;
`edit_voxel` MUST return the stored value. A voxel whose chunk is not loaded
MUST be skipped: `edit_voxel` MUST return `None` and write no message.

#### Scenario: Same value
- GIVEN a clean loaded chunk holding rock at a voxel
- WHEN rock is written there through the entry point
- THEN the chunk MUST stay clean and no `ChunkModified` MUST be written

#### Scenario: Unloaded chunk
- GIVEN no chunk loaded at the target
- WHEN a voxel is written there
- THEN `edit_voxel` MUST return `None` and no message MUST be written

### Requirement: Batch notifies once
`edit_voxels` and `VoxelEdits::set_many` MUST return the number of voxels
changed and MUST write at most one `ChunkModified` per chunk coordinate for
the whole batch.

#### Scenario: Many voxels in one chunk
- GIVEN a loaded chunk away from other chunks' borders
- WHEN ten interior voxels of it are changed in one batch
- THEN the call MUST return 10 and exactly one `ChunkModified` MUST be written

### Requirement: Framework edits use the entry point
`set_voxel_at`, `tick_mining`, the mining input adapter (and `AreaMiningPlugin`) and
`try_place_voxel` MUST edit voxels through the entry point.
`record_voxel_edit` MUST NOT be public. `Chunk::set` MAY be used on chunks
that are not attached to the world (generators, construction); on a loaded
chunk it bypasses the edit path, and its documentation MUST say so.

#### Scenario: set_voxel_at goes through the path
- GIVEN two loaded chunks side by side
- WHEN `set_voxel_at` writes the voxel at local x = 0 of the right chunk
- THEN `ChunkModified` MUST be written for both chunks
