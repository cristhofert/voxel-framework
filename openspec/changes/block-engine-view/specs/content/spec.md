# Content — delta for `block-engine-view`

New capability. Adds one requirement.

### Requirement: Engine properties come from the voxel type
`BlockDefinition::engine()` MUST return `BlockEngineProperties::from_voxel` of the definition's voxel value, and the `engine` field of its snapshot MUST hold the same value. The public API MUST NOT offer a way to set engine properties that differ from the voxel type.

#### Scenario: Definition of a voxel
- GIVEN a block definition for a voxel value, with a display name, attributes and tags
- WHEN its engine properties and its snapshot are read
- THEN both MUST equal `BlockEngineProperties::from_voxel` of that voxel
