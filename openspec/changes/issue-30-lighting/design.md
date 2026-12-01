# Design

## Where lights are created today

- `src/world/daycycle.rs`: `DayCyclePlugin` spawns one `DirectionalLight`
  tagged `SunLight` at startup, and every frame writes its illuminance and
  rotation, `ClearColor` and `GlobalAmbientLight::brightness`.
- `examples/basic_world.rs` spawns its own `DirectionalLight` in `setup`.
  `examples/minetest.rs` uses `DayCyclePlugin`.
- `src/render/` and `src/player/` create no lights.

Nothing else touches lights, so the new plugins only have to stay out of the
way of `DayCyclePlugin` and of lights a game spawns itself.

## Three plugins, one module

The request lists three independent needs. A game may want the headlamp
without the fixed sun (for example with the day cycle), so each need is its
own plugin in `src/lighting/`: `SceneLightingPlugin`, `HeadlampPlugin`,
`PlacedLightsPlugin`. All are Default Implementation plugins: replaceable
presentation, not rules. None is added to a Convenience bundle.

## Scene lighting follows a resource

`SceneLightingConfig { sun, fill, ambient }` is the shape the request
suggests. Each part is an `Option` and the default is all `None`, so the
plugin with a default config creates nothing and the framework chooses no
look. The defaults of the inner structs mirror Bevy's own light defaults
(`FillLightConfig` uses 1 000 lux, a tenth of the sun's) so `..default()` is
usable.

One system applies the resource when it changed, which includes the first
frame. It updates the existing entity instead of respawning it, despawns a
light whose part became `None`, and despawns extra entities with the same
marker. It writes only the fields the config owns (color, illuminance, shadow
flag, rotation); a game can still tune shadow bias or cascades on the entity.

Directions are "the way the light travels" as a `Vec3`, converted by
`light_rotation` with `Quat::from_rotation_arc(-Z, direction)`. A vector is
simpler for a game than a rotation and makes "fill opposes the sun" a
negation. A zero or non-finite vector falls back to straight down instead of
producing a NaN rotation.

The fill light is a second directional light with shadows always off. Its
direction is optional: `None` means opposite to the sun, which is what "fill
for the unlit side" needs; without a sun it shines straight up.

### Not fighting `DayCyclePlugin`

The sun uses a new marker, `SceneSunLight`, not the day cycle's `SunLight`.
The day cycle's query is `With<SunLight>`, so it never rotates the fixed sun,
and the scene system's queries are `With<SceneSunLight>` and
`With<SceneFillLight>`, so it never edits the animated one. Ambient is the one
shared target: `DayCyclePlugin` writes `GlobalAmbientLight::brightness` every
frame, so a game using both leaves `ambient` as `None`. `ambient: None` never
touches the resource, which is also why the default config changes nothing.
This is documented, not enforced; the plugins do not know about each other.

## The headlamp is a component, not a camera lookup

The request says "attaching a spotlight to the player camera". The framework
never discovers players or cameras, so the game marks the carrier with a
`Headlamp` component, which also holds the configuration. A component instead
of a resource supports more than one carrier and needs no entity id stored in
a resource.

The plugin keeps one child entity (`HeadlampLight` + `SpotLight`) per carrier.
A child inherits the carrier's transform, and a spot light shines along local
`-Z`, the direction a camera looks, so no per-frame follow system is needed.
`offset` moves the light in the carrier's local space.

`enabled: false` sets the child's `Visibility` to `Hidden` instead of
despawning it or zeroing the intensity: Bevy skips lights that are not
visible, the entity id stays stable, and the game's intensity value is kept.
`Headlamp::toggle()` is a convenience; the plugin reads no input.

Removing the component despawns the child (`RemovedComponents<Headlamp>`).
Despawning the carrier despawns the child through the hierarchy. The removal
system runs before the sync system, chained, so a remove-then-add within one
frame ends with a fresh light.

## Placed lights are records in a resource

Two shapes were considered:

- A component on a light entity the game spawns. The entity is the record, so
  a budget must hide or disable entities, "what is at this position" needs a
  query, and unloading has to decide whether to despawn the game's entity.
- A resource keyed by voxel position, `PlacedLights`, with entities derived
  from it.

The resource was chosen. Lookup, replacement and removal by position are map
operations, which is what placement and breaking code needs. The plugin owns
the entities completely (tagged `PlacedLightSource`), so the budget simply
does not spawn the inactive ones. `IVec3` voxel coordinates are the key;
`PlacedLight::offset` lets the light sit off-center, for example outside a
solid voxel.

### What happens when the chunk unloads

Records are not tied to chunk entities, so nothing is lost when a chunk
unloads. A record is active only if its chunk is loaded according to
`ChunkManager::is_loaded`; the light entity is despawned while the chunk is
unloaded and spawned again, from the same record, when it loads. Keeping
lights on in unloaded chunks was rejected: they would light space whose meshes
are gone and would use the budget for nothing.

The plugin does not react to `ChunkUnloadRequest` or `ChunkModified`. It
recomputes the active set each frame from the registry, the manager and the
viewer, which has no ordering dependency on the streaming systems and cannot
miss a message. The cost is one pass over all records and a sort per frame.
If a game records many thousands of lights, a spatial index can replace the
pass without changing the API.

Without a `ChunkManager` every chunk counts as loaded and without a
`ViewerPosition` the viewer is the origin, so the plugin also works outside a
streamed world and in tests.

### Budget

`PlacedLightBudget { max_active, max_distance }`. Selection is the pure
function `select_active_lights`: filter by distance, sort by distance and then
by voxel position, keep the first N. The tie-break makes the result
independent of hash-map order, so lights at equal distance do not flicker.
Defaults are 16 lights and no distance limit.

### What the framework does not do

- It does not remove a record when the voxel at its position is broken. The
  record is not a voxel; the game decides (for example on `VoxelBroken`).
- It does not save records. The game stores them with its own data through
  `iter` and `insert`. `PlacedLight` has no serde derive because `Color`
  serialization depends on a Bevy feature the crate does not enable.

## Scheduling

Everything runs in `Update`, in `LightingSystems::{Scene, Headlamp, Placed}`,
so a game can order its systems before a set to get same-frame results, or
gate a set with a run condition.

## Risks

- A command that adds the headlamp child to a carrier despawned in the same
  frame would reach Bevy's command error handler. The window is one sync
  point wide.
- The headlamp's off state relies on Bevy skipping lights whose
  `ViewVisibility` is false. This needs a visual check.
- Many shadow-casting placed lights are expensive; the budget limits the
  count but the game chooses `shadows_enabled`.
