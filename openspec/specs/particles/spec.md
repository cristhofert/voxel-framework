# Particles Specification

## Purpose

Define the optional ambient particles kept around the viewer (`src/particles/`).

Source of truth: this file. Last updated by archive of `issue-33-ambient-particles` on 2026-12-05.

## Requirements

### Requirement: Opt-in ambient particle plugin
`AmbientParticlesPlugin` MUST be a Default Implementation plugin that is not composed by `VoxelCorePlugin` or `VoxelPlugin`. It MUST initialize `AmbientParticlesConfig` and `ViewerPosition` without replacing instances the game inserted earlier. It MUST read the viewer only from `ViewerPosition` and MUST NOT discover cameras or players.

#### Scenario: Game config is kept
- GIVEN a game that inserts `AmbientParticlesConfig` and then adds the plugin
- WHEN a frame runs
- THEN the resource MUST still hold the game's values and `ViewerPosition` MUST exist

### Requirement: Deterministic placement in a volume around the viewer
Placement MUST be a pure function of the particle index, the viewer position, the elapsed time and the config, with no external random source. For a usable config every particle MUST lie within `volume_radius` of the viewer on each axis, and a particle MUST be visible only when it is closer to the viewer than `volume_radius`. With `drift_speed` zero, a particle MUST keep its world position while it stays inside the volume, and a particle that leaves the volume along an axis MUST reappear displaced by twice `volume_radius` along that axis. Particles MUST NOT be affected by gravity and MUST NOT expire. With a non-zero `drift_speed` each particle MUST move at that speed along a fixed direction of its own.

#### Scenario: Same inputs, same result
- GIVEN a config, a viewer position and a time
- WHEN the state of a particle is computed twice
- THEN both results MUST be equal

#### Scenario: Viewer moves
- GIVEN a resting field and a viewer that moves a short distance along X
- WHEN the states are computed before and after
- THEN most particles MUST have the same world position, and every other particle MUST have moved by twice `volume_radius` along X only

#### Scenario: Visible sphere
- GIVEN a usable config
- WHEN the states of all particles are computed
- THEN every visible particle MUST be closer to the viewer than `volume_radius` and every other particle MUST have scale zero

### Requirement: Sizes and edge fade
Each particle MUST have a fixed size between the two ends of `size_range`, in either order; negative or non-finite ends MUST be treated as zero. Within the fraction `edge_fade` (clamped to 0..=1) of the radius nearest to the surface of the volume, the drawn scale MUST decrease to zero at the surface; elsewhere it MUST equal the particle's size.

#### Scenario: Fade band
- GIVEN `edge_fade` of 0.5
- WHEN a visible particle is further from the viewer than half the radius
- THEN its scale MUST NOT exceed its size, and a particle nearer than half the radius MUST have exactly its size

### Requirement: Pooled entities and shared assets
The plugin MUST keep exactly `count` entities marked `AmbientParticle` with distinct indices `0..count` while the config is enabled and usable, and none otherwise. All of them MUST share one mesh handle and one unlit material handle, exposed as `AmbientParticleAssets`. Recycling MUST NOT spawn or despawn entities. Changes to `count`, `enabled`, `color` and `shape` at runtime MUST be applied without restarting; a color change MUST edit the shared material in place. A plugin whose config was never active MUST NOT allocate assets.

#### Scenario: Pool follows the config
- GIVEN a running pool of 200 particles
- WHEN `count` is set to 50, then to 80, then `enabled` to false
- THEN the pool MUST hold 50, then 80 particles with indices `0..80`, then none

#### Scenario: Shared handles
- GIVEN a running pool
- WHEN the particles' mesh and material handles are read
- THEN all MUST equal the handles in `AmbientParticleAssets`, and the material MUST be unlit with the configured color

#### Scenario: Unusable values
- GIVEN a `volume_radius` that is zero, negative or non-finite
- WHEN a frame runs
- THEN no particle MUST exist and no error MUST be raised
