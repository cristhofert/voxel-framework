# Exposed Faces — delta for `voxel-edit-path`

Modifies **Generated chunks have no exposed faces**: "edit function" in the
other requirements now means the `voxel-edits` entry point, and
`record_voxel_edit` is no longer public. Other requirements are unchanged.

### Requirement: Generated chunks have no exposed faces
A new chunk, and a chunk filled with `Chunk::set`, MUST report no exposed
faces. The record MUST be updated by the `voxel-edits` entry point and by
loading a saved chunk; `Chunk::set` MUST NOT update it.

#### Scenario: Generated floor
- GIVEN a chunk filled by a generator
- WHEN its record is read
- THEN `has_exposed_faces()` MUST be false
