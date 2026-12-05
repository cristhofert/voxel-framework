# Mining Overlay Specification

## Purpose

Define the optional overlay that shows mining progress on the targeted voxel (`src/world/`).

Source of truth: this file. Last updated by archive of `issue-35-mining-overlay` on 2026-12-05.

## Requirements

### Requirement: Opt-in and defaults
`MiningOverlayPlugin` MUST NOT be part of `VoxelCorePlugin` or `VoxelPlugin`. It MUST initialize `MiningOverlayConfig` without replacing a resource the game inserted earlier. The default config MUST be `visible: true`, no stages, no mesh and `scale: 1.002`, and with it no overlay entity MUST exist. The plugin MUST only read `MiningState`; when that resource is missing it MUST do nothing.

#### Scenario: Defaults
- GIVEN the plugin and no config inserted by the game
- WHEN a voxel is being mined and a frame runs
- THEN no entity with `MiningOverlay` MUST exist

#### Scenario: Config inserted by the game
- GIVEN a config inserted before the plugin is added
- WHEN the app starts
- THEN the resource MUST keep the game's values

#### Scenario: No mining state
- GIVEN the plugin without `MiningPlugin`
- WHEN a frame runs
- THEN no overlay MUST exist and nothing MUST panic

### Requirement: Progress to stage
`mining_overlay_stage(progress, stage_count)` MUST return `None` when `stage_count` is zero or `progress` is NaN. Otherwise it MUST clamp `progress` to `[0, 1]` and return `min(floor(progress * stage_count), stage_count - 1)`. The result MUST NOT decrease as progress increases.

#### Scenario: Even split
- GIVEN four stages
- WHEN progress is `0.0`, `0.24`, `0.25`, `0.5`, `0.75` and `1.0`
- THEN the stage MUST be `0`, `0`, `1`, `2`, `3` and `3`

#### Scenario: Out of range
- GIVEN four stages
- WHEN progress is negative, above one or infinite
- THEN the stage MUST be the first or the last one respectively

#### Scenario: Nothing to show
- GIVEN zero stages, or NaN progress
- WHEN the stage is computed
- THEN the result MUST be `None`

### Requirement: Overlay entity
While `MiningState::target` is set, the config is visible, a stage exists for the current progress and a mesh is available, exactly one entity with `MiningOverlay` MUST exist. It MUST carry `Mesh3d`, `MeshMaterial3d<StandardMaterial>` with the stage's material, and a `Transform` centered on the targeted voxel (`chunk_coord * 16 + local + 0.5`), not rotated, scaled uniformly by `MiningOverlayConfig::scale` (`1.0` when that value is not finite and positive). `MiningOverlay` MUST record the target and the stage index. The mesh MUST be the stage's mesh, else the config's mesh, else a cube one voxel wide created by the plugin. The overlay MUST be a separate entity; chunk entities, their meshes and their material MUST NOT be modified.

#### Scenario: Overlay appears
- GIVEN four stages and a target at chunk `(0,0,0)`, local `(1,2,3)`, progress `0`
- WHEN a frame runs
- THEN one overlay MUST exist at `(1.5, 2.5, 3.5)` with scale `1.002`, stage `0` and the first stage's material

#### Scenario: Stage mesh
- GIVEN a shared mesh in the config and a different mesh on the second of two stages
- WHEN progress moves from the first stage to the second
- THEN the overlay MUST use the shared mesh and then the stage's mesh

#### Scenario: No mesh available
- GIVEN stages, no configured mesh and no `Assets<Mesh>` resource
- WHEN a voxel is being mined
- THEN no overlay MUST exist, and one MUST appear once a mesh is configured

### Requirement: Overlay updates and removal
When the stage changes, the same entity MUST get the new stage's material (and mesh). When the target changes, the same entity MUST move to the new voxel. When progress changes inside one stage, no component of the overlay MUST be written. The overlay MUST be despawned in the first `PostUpdate` in which `MiningState::target` is `None` (mining stopped or the voxel broke), the config is not visible, or no stage exists. The update MUST run in `PostUpdate`, in `MiningOverlaySystems`, before transform propagation, so it reflects the state left by `Update` systems of the same frame.

#### Scenario: Stage change
- GIVEN an overlay on the first of four stages
- WHEN progress reaches `0.8`
- THEN the same entity MUST have stage `3` and the fourth material, and its mesh MUST be unchanged

#### Scenario: Target change
- GIVEN an overlay on one voxel
- WHEN the target becomes another voxel with progress `0`
- THEN the same entity MUST be centered on the new voxel with stage `0`

#### Scenario: Mining stops
- GIVEN an overlay
- WHEN `stop_mining` is called and a frame runs
- THEN no overlay MUST exist

#### Scenario: Hidden or without stages
- GIVEN an overlay
- WHEN `visible` becomes `false`, or the stages are cleared
- THEN no overlay MUST exist, and it MUST return when `visible` is `true` again while stages exist

#### Scenario: Progress inside one stage
- GIVEN an overlay at progress `0.3` of four stages
- WHEN progress becomes `0.4`
- THEN the change ticks of its `MiningOverlay`, `Transform`, `Mesh3d` and material components MUST be unchanged
