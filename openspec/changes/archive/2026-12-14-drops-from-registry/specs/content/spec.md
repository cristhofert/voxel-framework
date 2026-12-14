# Content — delta for `drops-from-registry`

Adds two requirements to the `content` capability.

### Requirement: Drops of a broken voxel
`DropsPlugin<V, I>` MUST spawn, for each `VoxelBroken`, the drops that `BlockDropRegistry::drops_for_voxel` returns for the voxel of that byte, seeded by the broken voxel's world position. `drops_for_voxel` MUST return nothing for a voxel without a block definition or for a block without drops, MUST roll each drop's chance and count deterministically from the seed, and MUST give the same results for the same registry, voxel and seed.

#### Scenario: Registered drop
- GIVEN stone defined as a block whose drop is two coal
- WHEN a stone voxel is broken
- THEN one dropped item of two coal MUST appear at the voxel's position

#### Scenario: No definition, no drop
- GIVEN a voxel whose byte equals an item byte, with no block definition or no drops
- WHEN it is broken
- THEN no dropped item MUST appear

#### Scenario: Several drops and chance
- GIVEN a block with a guaranteed cobblestone drop and a coal drop of chance `0.0`
- WHEN its drops are rolled for any seed
- THEN only the cobblestone MUST be returned

### Requirement: Replacing the drops of a block
`BlockDropRegistry::replace_drops` MUST make the given drops the only drops of the block id, and an empty list MUST leave the block without drops.

#### Scenario: Override a built-in drop
- GIVEN the built-in terrain drops, where wood drops wood
- WHEN the game replaces the drops of `wood` with one log
- THEN breaking wood MUST drop one log and nothing else
