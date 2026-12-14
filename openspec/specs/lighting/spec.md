# Lighting Specification

## Purpose

Define the optional lighting plugins (`src/lighting/`): the scene sun, fill and ambient light, the headlamp, and point lights placed by voxel position.

Source of truth: this file. Last updated by archive of `plugin-dependency-direction` on 2026-12-14.

## Requirements

### Requirement: Lighting plugins are explicit
`SceneLightingPlugin`, `HeadlampPlugin` and `PlacedLightsPlugin` MUST be Default Implementation plugins and MUST NOT be added by `VoxelCorePlugin` or `VoxelPlugin`. Each plugin MUST work without the other two. Their systems MUST run in `Update`, in `LightingSystems::Scene`, `LightingSystems::Headlamp` and `LightingSystems::Placed`.

#### Scenario: Bundles unchanged
- GIVEN an app with `VoxelPlugin` and none of the lighting plugins
- WHEN it runs
- THEN no entity tagged `SceneSunLight`, `SceneFillLight`, `HeadlampLight` or `PlacedLightSource` MUST exist

### Requirement: Scene lighting defaults
`SceneLightingPlugin` MUST initialize `SceneLightingConfig` without replacing a resource the game inserted earlier. The default config MUST have `sun`, `fill` and `ambient` all `None`. With that config the plugin MUST NOT spawn a light and MUST NOT write `GlobalAmbientLight`.

#### Scenario: Default config
- GIVEN the plugin, no config inserted by the game, and a `GlobalAmbientLight` with brightness `123`
- WHEN two frames run
- THEN no sun or fill entity MUST exist and the ambient brightness MUST still be `123`

### Requirement: Fixed sun and fill light
When `sun` is `Some`, exactly one entity tagged `SceneSunLight` MUST exist with a `DirectionalLight` carrying the configured color, illuminance and shadow flag, rotated so its local `-Z` points along `direction`. When `fill` is `Some`, exactly one entity tagged `SceneFillLight` MUST exist with the configured color and illuminance and shadows disabled. The fill direction MUST be its explicit `direction` when that is a finite non-zero vector, otherwise the opposite of the sun direction, otherwise straight up. A zero or non-finite sun direction MUST count as straight down. A config change MUST update the existing entities, and a part set to `None` MUST despawn its entity.

#### Scenario: Sun and fill
- GIVEN a config with a sun shining straight down with shadows and a fill light with no direction
- WHEN a frame runs
- THEN one sun MUST exist with the configured values facing down, and one fill light MUST exist without shadows facing up

#### Scenario: Config changed at runtime
- GIVEN a running app with a sun
- WHEN the sun illuminance is changed, and later the config is reset to its default
- THEN the same sun entity MUST first carry the new illuminance, and after the reset no sun or fill entity MUST exist

#### Scenario: Invalid direction
- GIVEN a direction that is zero, NaN or infinite
- WHEN `light_rotation` is called
- THEN the rotation MUST point local `-Z` straight down

### Requirement: Ambient values
When `ambient` is `Some`, its color and brightness MUST be written to `GlobalAmbientLight` when the config changes, inserting the resource if it is missing. When `ambient` is `None` the resource MUST NOT be read or written.

#### Scenario: Ambient written or inserted
- GIVEN a config with ambient values
- WHEN a frame runs in an app with the resource and in an app without it
- THEN in both the resource MUST carry the configured color and brightness

### Requirement: Scene lighting does not edit other lights
The scene system MUST only edit entities tagged `SceneSunLight` or `SceneFillLight`. A directional light tagged with the day cycle's `SunLight`, or with no tag, MUST keep its values.

#### Scenario: Day-cycle sun present
- GIVEN a config with a sun and another directional light tagged `SunLight` with illuminance `999`
- WHEN a frame runs
- THEN the other light MUST still have illuminance `999` and exactly one `SceneSunLight` MUST exist

### Requirement: Headlamp on a marked entity
For each entity with a `Headlamp` component, `HeadlampPlugin` MUST keep exactly one child entity tagged `HeadlampLight` with a `SpotLight` carrying the component's color, intensity, range, radius, inner angle, outer angle and shadow flag, and a local translation equal to `offset`. The plugin MUST NOT create a light for an entity without the component and MUST NOT read input. `Headlamp::default()` MUST equal Bevy's default spot light values, enabled, with zero offset.

#### Scenario: Marked entity
- GIVEN an entity with a configured `Headlamp`
- WHEN two frames run
- THEN it MUST have exactly one child light with the configured values and offset

#### Scenario: Unmarked entity
- GIVEN an entity without `Headlamp`
- WHEN a frame runs
- THEN it MUST have no child light

### Requirement: Headlamp switch and updates
The child light's `Visibility` MUST be `Inherited` while `enabled` is true and `Hidden` while it is false, including on the frame the light is created. A change to the component MUST update the same child entity. `Headlamp::toggle()` MUST flip `enabled` and return the new value.

#### Scenario: Toggle
- GIVEN an enabled headlamp with its light
- WHEN `toggle()` is called and a frame runs, twice
- THEN the same light entity MUST be hidden and then inherited again

#### Scenario: Spawned disabled
- GIVEN a `Headlamp` spawned with `enabled: false`
- WHEN a frame runs
- THEN its light MUST exist and be hidden

### Requirement: Headlamp removal
Removing the `Headlamp` component MUST despawn its child light and leave other headlamps untouched. Despawning the carrier MUST despawn its light.

#### Scenario: Component removed
- GIVEN two carriers with lights
- WHEN the component is removed from one and a frame runs
- THEN that carrier's light MUST be gone and the other carrier MUST still have one light

### Requirement: Placed light records
`PlacedLights` MUST store at most one `PlacedLight` per voxel position, with insert (returning the replaced record), remove, get, mutable get, contains, length, iteration and clear. A record MUST NOT be removed by anything except `remove` and `clear`. `PlacedLightsPlugin` MUST initialize `PlacedLights` and `PlacedLightBudget` without replacing resources the game inserted earlier. The default budget MUST be 16 lights with no distance limit.

#### Scenario: Registry operations
- GIVEN an empty registry
- WHEN a record is inserted, replaced, read and removed
- THEN each operation MUST return the documented value and the length MUST follow

### Requirement: Active placed lights
A record MUST be active when the chunk containing its voxel is loaded according to `ChunkManager` (every chunk counts as loaded when the resource is absent), its light position is within `max_distance` of the `ViewerPosition` (the origin when the resource is absent), and it is among the `max_active` nearest such records. Ties MUST be broken by voxel position so the result does not depend on iteration order. A `max_active` of zero or a negative `max_distance` MUST make no record active; a NaN `max_distance` MUST count as no limit. Each active record MUST have exactly one entity tagged `PlacedLightSource` with a `PointLight` carrying the record's values, at the voxel center plus the record's offset. An inactive or removed record MUST have none.

#### Scenario: Nearest within the budget
- GIVEN a budget of two and three records at increasing distance from the viewer
- WHEN a frame runs, the viewer moves next to the farthest record, and a frame runs
- THEN first the two nearest MUST have entities, and afterwards the two nearest to the new position

#### Scenario: Record changed or removed
- GIVEN an active record
- WHEN its values are changed and a frame runs, and then it is removed and a frame runs
- THEN the same entity MUST first carry the new values and position, and then MUST be despawned

### Requirement: Placed lights and chunk unloading
When the chunk containing a record's voxel is not loaded, the record MUST be kept and its light entity MUST be despawned. When the chunk is loaded again the light MUST be spawned again from the same record.

#### Scenario: Unload and reload
- GIVEN a record in a loaded chunk and a record in a chunk that was never loaded
- WHEN a frame runs, the first chunk is unregistered, a frame runs, the chunk is registered again and a frame runs
- THEN only the first record MUST have an entity at first, neither MUST have one while it is unloaded with both records still present, and the first MUST have one again after the reload

### Requirement: World clock
The Engine resource `WorldClock` MUST hold `time_of_day` in `[0, 1)`
(`0.0` midnight, `0.5` noon; default `0.35`) and `day_length_secs`
(default `600.0`). `WorldClockPlugin` MUST initialize it without replacing a
resource the game inserted, and MUST advance `time_of_day` by
`delta / day_length_secs` every `Update`, wrapping at `1.0`. A
non-positive or non-finite day length MUST freeze the clock.

#### Scenario: Advance and wrap
- GIVEN `time_of_day = 0.99` and `day_length_secs = 10`
- WHEN 0.2 seconds pass
- THEN `time_of_day` MUST be `0.01` within rounding

#### Scenario: Frozen
- GIVEN `day_length_secs = 0`
- WHEN time passes
- THEN `time_of_day` MUST NOT change

### Requirement: Day cycle reads the clock
`DayCyclePlugin`, `DayCycleConfig` and `SunLight` MUST be in the `lighting`
module. `DayCyclePlugin` MUST add `WorldClockPlugin` when it was not added,
and MUST set the sun, ambient light and sky from `WorldClock::time_of_day`
and the light parameters of `DayCycleConfig` (`max_illuminance`,
`day_ambient`, `night_ambient`), with the same values as before for the same
time of day.

#### Scenario: Noon
- GIVEN `DayCyclePlugin` and `WorldClock::time_of_day = 0.5` with a frozen clock
- WHEN a frame runs
- THEN the sun illuminance MUST be `DayCycleConfig::max_illuminance`
