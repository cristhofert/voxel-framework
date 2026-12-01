# Lighting plugins: fixed sun with fill light, headlamp, placed lights

Request #30: the only lighting tool is `DayCyclePlugin`, which animates a sun.
A game that wants a fixed sun, a faint fill light for the unlit side, a light
carried by the player or lights placed in the world has to spawn engine lights
directly. The framework should provide the tool; every color, size and timing
stays in the game.

Scope:

- New module `src/lighting/` with three explicit Default Implementation
  plugins.
- `SceneLightingPlugin` and the `SceneLightingConfig` resource: optional
  `sun` (`SunConfig`), optional `fill` (`FillLightConfig`), optional `ambient`
  (`AmbientConfig`). Marker components `SceneSunLight` and `SceneFillLight`.
  Helper `light_rotation`.
- `HeadlampPlugin` and the `Headlamp` component: a spot light child, tagged
  `HeadlampLight`, of the entity the game marks, with an `enabled` switch.
- `PlacedLightsPlugin`, the `PlacedLights` resource (records of `PlacedLight`
  keyed by voxel position) and `PlacedLightBudget` (nearest N, maximum
  distance). Marker component `PlacedLightSource`. Helpers
  `placed_light_voxel`, `placed_light_chunk`, `select_active_lights`.
- `LightingSystems` system sets.
- Out of scope: voxel light propagation, baked or per-vertex light, any change
  to the chunk mesh, vertex format, mesher or chunk shader; input bindings for
  the headlamp; saving placed lights; removing a placed light when its voxel
  is broken; changes to `DayCyclePlugin`; changes to the examples.

Consumer impact: additive. No existing plugin, bundle, resource or example
changes. The new plugins are not part of `VoxelCorePlugin` or `VoxelPlugin`,
and each one creates nothing until the game configures it.

Affected modules: `src/lighting/` (new), `src/lib.rs`, `src/prelude.rs`,
`src/plugin_category.rs`.

Rollback: revert the change, or do not add the plugins.

Substantial because it adds public plugins and types. SDD files are maintained
directly because the referenced SDD skills are not installed in this
environment.
