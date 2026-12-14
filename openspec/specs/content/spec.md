# Content Specification

## Purpose

Define the author-registered block, item and drop data (`src/content/`) that the
framework's mining, placement and drop systems read, and what the voxel type
itself decides.

Source of truth: this file. Last updated by archive of `block-engine-view`, `mining-data-in-registries`, `drops-from-registry`, `place-held-item` on 2026-12-14.

## Requirements

### Requirement: Engine properties come from the voxel type
`BlockDefinition::engine()` MUST return `BlockEngineProperties::from_voxel` of the definition's voxel value, and the `engine` field of its snapshot MUST hold the same value. The public API MUST NOT offer a way to set engine properties that differ from the voxel type.

#### Scenario: Definition of a voxel
- GIVEN a block definition for a voxel value, with a display name, attributes and tags
- WHEN its engine properties and its snapshot are read
- THEN both MUST equal `BlockEngineProperties::from_voxel` of that voxel

### Requirement: Mining data of a block
A `BlockDefinition` MUST carry a hardness (default `1.0`; `0.0` means unbreakable) and a mining level (default `0`). `BlockRegistry::hardness_of` and `mining_level_of` MUST return the values of the definition registered for a voxel, and `1.0` and `0` for a voxel without one. `VoxelType` MUST NOT define hardness or mining level.

#### Scenario: Defined and undefined voxels
- GIVEN a registry with stone at hardness `3.0`, level `1`, and no definition for sand
- WHEN the hardness and level of stone and sand are read
- THEN stone MUST give `3.0` and `1`, and sand `1.0` and `0`

### Requirement: Tool data of an item
An `ItemDefinition` MUST carry a tool level (default `0`) and a tool speed (default `1.0`). `ItemRegistry::tool_of` MUST return them for an item with a definition, and level `0`, speed `1.0` for one without. `ItemType` MUST NOT define a tool level or speed.

#### Scenario: Tool and bare hand
- GIVEN an item registry with an iron pickaxe as a tool of level `2`, speed `4.0`
- WHEN the tool data of the pickaxe and of an undefined item are read
- THEN the pickaxe MUST give `2` and `4.0`, and the other item `0` and `1.0`

### Requirement: Mining reads the registries
`tick_mining` MUST compute the break time of a voxel from `BlockRegistry::hardness_of`. The mining input adapter MUST gate progress on `BlockRegistry::mining_level_of` against the tool level, and MUST take the tool level and speed of the held item from `ItemRegistry::tool_of`. The crosshair raycast adapter MUST use the same mining level. Without a registry resource, each MUST behave as with an empty registry.

#### Scenario: Hard block, weak tool
- GIVEN stone defined at hardness `3.0`, level `1`, and the player holding an item without a definition
- WHEN the left button is held at stone
- THEN no progress MUST be made, and the crosshair MUST be idle

#### Scenario: Hard block, right tool
- GIVEN the same stone and the player holding a pickaxe of level `1`, speed `1.0`
- WHEN the left button is held at stone for `3.0 × break_time` seconds
- THEN the stone MUST break

#### Scenario: No registries
- GIVEN the mining plugins without `VoxelContentPlugin` or `ItemContentPlugin`
- WHEN the left button is held at any solid voxel for `break_time` seconds
- THEN the voxel MUST break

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

### Requirement: Voxel placed by an item
An `ItemDefinition` MAY name the voxel the item places (`places`). `ItemRegistry::voxel_for` MUST return that voxel for the item, and MUST return nothing for an item without a definition, for a definition without a voxel, and for a definition that names air.

#### Scenario: Placeable and plain items
- GIVEN dirt defined as placing the dirt voxel and coal defined without a voxel
- WHEN `voxel_for` is asked for dirt, coal and an undefined item
- THEN it MUST return the dirt voxel, nothing, and nothing

### Requirement: The placement adapter places the held item
On a right-button press, `PlacementInputPlugin<V, I>` MUST place the voxel of the item in the selected hotbar slot of the `PrimaryContainer` at the free voxel in front of the face the camera ray hits within `INTERACTION_REACH` (6 world units), and MUST remove one unit of that slot when the placement succeeds. It MUST place nothing and consume nothing when the slot is empty, when the item places no voxel, during the cooldown, or when the placement fails.

#### Scenario: Place the held item
- GIVEN three dirt in the selected slot, registered as placing the dirt voxel
- WHEN the player presses the right button facing a wall within reach, after the cooldown
- THEN a dirt voxel MUST appear in front of the wall and the slot MUST hold two dirt

#### Scenario: The last unit empties the slot
- GIVEN one dirt in the selected slot
- WHEN it is placed
- THEN the slot MUST be empty

#### Scenario: Nothing to place
- GIVEN an empty selected slot, or coal (no voxel) in it
- WHEN the player presses the right button
- THEN no voxel MUST be placed and the inventory MUST not change

#### Scenario: Cooldown
- GIVEN dirt in the selected slot and a placement in the previous frame
- WHEN the player presses the right button before the cooldown ends
- THEN no voxel MUST be placed and the slot MUST keep its count

#### Scenario: Reach
- GIVEN a wall farther than `INTERACTION_REACH` (6 world units)
- WHEN the player presses the right button
- THEN nothing MUST be placed
