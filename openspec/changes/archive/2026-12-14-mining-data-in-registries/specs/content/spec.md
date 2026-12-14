# Content — delta for `mining-data-in-registries`

Adds three requirements to the `content` capability.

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
