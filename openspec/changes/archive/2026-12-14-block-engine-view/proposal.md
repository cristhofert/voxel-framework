# Block engine properties derived from the voxel type

Step 1 of #179 (see `exploration.md`). `CONTRACT.md` section 7: traits are
the engine contract. `BlockEngineProperties` (mesh, collision, opacity,
color, texture layers) is documented as the engine contract of a block, but
meshing, collision and rendering read `VoxelType`; a game can set different
values with `BlockDefinition::engine_properties`, and nothing reads them. Two
sources, one of them dead.

Scope:

- `BlockDefinition::engine()` always returns
  `BlockEngineProperties::from_voxel(voxel)`, computed when asked.
- `BlockDefinition::engine_properties` (the setter) is removed, and so are
  `BlockEngineProperties::new` and `::empty`, which only served it.
- `BlockEngineProperties` stays a plain serializable value, and the
  `engine` field of `BlockContentSnapshot` stays, so snapshots and tools are
  unchanged for definitions that did not override it.

Affected: `src/content/mod.rs`, `examples/content_definitions.rs`, CHANGELOG,
`CONTRACT.md` (section 7 status).

Consumer impact (breaking, 0.15.0):

- Code that calls `engine_properties(..)`, `BlockEngineProperties::new` or
  `::empty` stops compiling.
- A snapshot of a definition that overrode its engine properties now shows
  the voxel type's values, which are what the engine always used.

## Migration

Remove the `engine_properties(..)` call. To change how a block is drawn or
collides, change its `VoxelType` implementation (`is_solid`, `color`,
`alpha`, `texture_layer`), which is what the engine reads. Game-specific
facts that are not engine contracts go in attributes or tags.

Rollback: revert the PR.
