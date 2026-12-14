# Persistence — delta for `voxel-edit-path`

Modifies the requirement **Unsaved-change tracking**: `Chunk::states` is no
longer public, so there is no unobserved write. Other requirements are
unchanged.

### Requirement: Unsaved-change tracking
A `Chunk<V>` MUST report through `is_dirty()` whether its voxels or state
bytes changed since it was created, generated, restored or last saved. A chunk
from `Chunk::new()` MUST be clean. `set` and `set_state` MUST mark the chunk
dirty when they change a stored value and MUST NOT when they write the value
already stored. `mark_clean()` and `mark_dirty()` MUST set the flag directly.
The voxel and state arrays MUST NOT be writable except through those methods.

#### Scenario: Editing marks the chunk
- GIVEN a clean chunk
- WHEN a voxel or a state byte is set to a different value
- THEN `is_dirty()` MUST return `true`

#### Scenario: Writing the same value
- GIVEN a clean chunk
- WHEN a voxel and a state byte are set to the values they already hold
- THEN `is_dirty()` MUST return `false`
