# Items — delta for `single-voxel-mining`

Replaces the requirement "Per-voxel patch tool eligibility" of the `items`
capability (the input adapter no longer has a fixed 2×2 patch) with the
requirements below. Other requirements are unchanged.

### Requirement: The mining adapter breaks one voxel
When the voxel hit by the camera ray within `MiningConfig::reach` breaks,
`mining_input_system` MUST break that voxel only, unless an
`AreaMiningConfig` resource is present. `MiningConfig::reach` MUST default
to `6.0`.

#### Scenario: One voxel by default
- GIVEN a wall of breakable voxels in front of the camera and no `AreaMiningPlugin`
- WHEN the player holds the mine button until the hit voxel breaks
- THEN exactly that voxel MUST become air and exactly one `VoxelBroken` MUST be sent

#### Scenario: Reach comes from the configuration
- GIVEN a breakable voxel 3.5 world units in front of the camera
- WHEN `MiningConfig::reach` is `3.0`
- THEN the voxel MUST NOT break
- AND with the default reach it MUST break

### Requirement: Opt-in area mining
With `AreaMiningPlugin::new(size)`, when the primary voxel breaks the adapter
MUST also break the other voxels of a `size × size` square on the struck
face, in the plane of that face. An odd size MUST be centered on the primary
voxel; an even size MUST extend from it toward the quadrant of the face the
ray hit. A size of `0` or `1` MUST break only the primary voxel. Each extra
voxel MUST independently require `tool_level >= mining_level`, MUST NOT
break when its hardness is `0.0`, and MUST send `VoxelBroken` and
`ChunkModified` when it breaks. Ineligible voxels MUST remain intact and
MUST NOT send `VoxelBroken` or create drops.

#### Scenario: 2×2 area
- GIVEN `AreaMiningPlugin::new(2)` and a wall of breakable voxels
- WHEN the ray hits the upper-right quadrant of a voxel's face and the voxel breaks
- THEN that voxel and its right, upper and upper-right neighbors MUST break, and four `VoxelBroken` MUST be sent

#### Scenario: 3×3 area
- GIVEN `AreaMiningPlugin::new(3)` and a wall of breakable voxels
- WHEN the hit voxel breaks
- THEN the nine voxels of the square centered on it MUST break and nothing outside it

#### Scenario: Neighbor above the tool level
- GIVEN `AreaMiningPlugin::new(2)`, bare hands, and a level-two ore inside the square
- WHEN the primary voxel breaks
- THEN the ore MUST remain without a `VoxelBroken` or drop, and the other voxels MUST break

#### Scenario: Unbreakable neighbor
- GIVEN `AreaMiningPlugin::new(2)` and a voxel of hardness `0.0` inside the square
- WHEN the primary voxel breaks
- THEN that voxel MUST remain
