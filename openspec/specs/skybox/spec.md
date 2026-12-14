# Skybox Specification

## Purpose

Define the sky drawn behind the world (`src/skybox/`). This spec covers the static sky mode; the starfield and color modes have no accepted requirements yet.

Source of truth: this file. Last updated by archive of `neutral-defaults` on 2026-12-14.

## Requirements

### Requirement: Existing modes unchanged
The default is no longer the starfield (see "Plain default sky"). The `Starfield` and `Color` modes MUST produce the same `ClearColor` and entities as before when chosen.

#### Scenario: Default configuration
- GIVEN `SkyboxMode::Starfield(StarfieldConfig::default())` inserted by the game
- WHEN `SkyboxPlugin` starts
- THEN the sky MUST be the starfield with 800 stars, radius 900 and star size 0.5

### Requirement: Static sky description
`SkyboxMode::Static(StaticSkyConfig)` MUST set `ClearColor` to `background` and spawn the figures of every layer as unlit meshes parented to one `SkyboxRoot` entity. `StaticSkyConfig::default()` MUST be a black background, radius 900, seed 0, `follow_viewer` true and no layers. `SkyLayer::default()` MUST be zero cubes of size 1, no colors (white), `Even` placement over the full sphere, `FaceCenter` orientation and no animation.

#### Scenario: Plain colored sky
- GIVEN a static sky with a background color and no layers
- WHEN the layout is generated
- THEN it MUST contain no figures

#### Scenario: Several layers
- GIVEN a static sky with layers of 10 and 20 figures
- WHEN the layout is generated
- THEN it MUST hold one list per layer, in order, with 10 and 20 figures

### Requirement: Deterministic layout
`generate_sky_layer` and `generate_sky_layout` MUST be pure: the same inputs MUST give the same figures in the same order, using only the crate's `noise::hash3`. Every figure MUST lie at the configured radius from the sky center. With `Scattered` placement a different seed or a different layer index MUST give a different layout. `Even` placement MUST NOT depend on the seed.

#### Scenario: Same configuration twice
- GIVEN a configuration with scattered layers
- WHEN the layout is generated twice
- THEN both results MUST be equal

#### Scenario: Different seed
- GIVEN one scattered layer
- WHEN it is generated with two seeds, or with two layer indices
- THEN the results MUST differ

### Requirement: Starfield equivalent
`StaticSkyConfig::from_starfield` MUST return a black background, the starfield radius, `follow_viewer` false and one layer of world-aligned cubes with the starfield count, size and color, whose positions equal the ones the starfield mode spawns.

#### Scenario: Positions
- GIVEN a starfield configuration
- WHEN its static equivalent is generated
- THEN figure `i` MUST be at the golden-angle spiral position of star `i`, with identity rotation

### Requirement: Region
A layer MUST place figures only inside its `SkyRegion`: directions whose elevation relative to `axis` is between `min_elevation` and `max_elevation`, accepted in either order. A zero or non-finite axis MUST behave as `+Y`. `SkyRegion::cap(center, half_angle)` MUST keep figures within `half_angle` of `center`.

#### Scenario: Band
- GIVEN a band from 10 to 30 degrees
- WHEN a layer is generated with either placement
- THEN every figure's elevation MUST be inside the band

#### Scenario: Cap
- GIVEN a cap of 15 degrees around a direction
- WHEN a scattered layer is generated
- THEN every figure MUST be within 15 degrees of that direction

### Requirement: Size, color and orientation per figure
Each figure's size MUST lie inside the layer's `SkyRange`, given in either order. Its color MUST be picked from `colors` in proportion to the weights; negative and non-finite weights MUST count as zero; with all weights zero the first color MUST be used; an empty list MUST mean white. `FaceCenter` MUST point the figure's local `+Z` at the sky center; `WorldAligned` MUST leave the rotation as identity.

#### Scenario: Zero-weight color
- GIVEN colors weighted 0, 3 and 1
- WHEN many figures are generated
- THEN none MUST use the first color and the second MUST be used more than the third

### Requirement: Brightness variation
With `animation` set, each figure MUST belong to a group below `groups` (at least one group), and `sky_brightness` MUST stay between `1 - amplitude` and `1` with `amplitude` clamped to `[0, 1]`, repeat with the group's period, and return `1` for a period that is not a positive finite number. A layer without animation MUST use group 0 and MUST NOT be animated.

#### Scenario: Cosine cycle
- GIVEN amplitude 0.4, period 10 s and phase 0
- WHEN brightness is evaluated at 0 s and 5 s
- THEN it MUST be 1.0 and 0.6

### Requirement: Following the viewer
With `follow_viewer` true the sky root MUST carry `SkyFollowViewer`, and each frame its translation MUST be set to `ViewerPosition` when that resource exists. Roots without the marker MUST NOT be moved.

#### Scenario: Marked and unmarked roots
- GIVEN one root with `SkyFollowViewer`, one without, and a `ViewerPosition`
- WHEN a frame runs
- THEN only the marked root MUST be at the viewer position

### Requirement: Plain default sky
`SkyboxConfig::default()` and `SkyboxMode::default()` MUST be
`SkyboxMode::Color(DEFAULT_SKY_COLOR)`, a light daytime blue, and spawn no
sky entities. `world.toml` has no sky section (see the `persistence`
requirement "world.toml has no presentation sections").

#### Scenario: Default configuration
- GIVEN no `SkyboxConfig` inserted by the game
- WHEN `SkyboxPlugin` starts
- THEN `ClearColor` MUST be `DEFAULT_SKY_COLOR` and no `SkyboxRoot` entity MUST exist
