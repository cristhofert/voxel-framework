# Design

## A periodic field instead of per-particle state

The issue asks for particles that are "kept in a volume around the viewer and
recycled when they leave it". The usual way is to store a position per
particle and respawn it when it gets too far. That needs a random source for
the respawn point, makes the result depend on frame history, and behaves badly
when the viewer teleports (every particle is out of range at once).

Here each particle has a home inside a cube of side `2 * volume_radius`,
hashed from its index and the seed with `noise::hash3`. The field is treated
as periodic and the particle is drawn at the copy of its home nearest to the
viewer: `home + round((viewer - home) / period) * period`, per axis. Leaving
the volume on one side and reappearing on the other is then a consequence of
the formula, not an event. The whole rule is the pure function
`ambient_particle_state(index, viewer, elapsed_secs, &config)`; the only
per-entity state is the index.

Because the result is `home` plus a whole number of periods, a resting
particle has exactly the same world coordinates on every frame while it stays
in the volume, so it does not shimmer and its `Transform` is not rewritten.

## Sphere with an edge fade

A cube that wraps shows particles popping at its faces. Only the inscribed
sphere is shown, and the scale goes to zero over the outer `edge_fade`
fraction of the radius, so a particle is already invisible when it is
recycled. The cost is that `count` is the pool size, not the visible number:
the sphere is about 52 % of the cube. This is documented on the field. The
alternative, respawning on the sphere's surface, would bring back state and a
random source.

## Entities and assets, following `fragments`

Like `FragmentPlugin`, every particle is an entity with `Mesh3d` and
`MeshMaterial3d<StandardMaterial>` that share one mesh and one unlit material,
kept in a resource (`AmbientParticleAssets`). Differences, each for a reason:

- The mesh has unit size and the particle size is the `Transform` scale, so a
  size range still needs only one mesh.
- Entities are never despawned for recycling; the pool only changes when
  `count` or `enabled` changes.
- Assets are created lazily in the first frame with active particles and
  follow `shape` and `color` at runtime, instead of being fixed at `Startup`.
  The material is edited in place so entities keep their handle.
- Particles carry `NotShadowCaster`: an unlit material still casts shadows.

`FragmentPlugin` itself is not touched.

## Scheduling

Three chained systems in `PostUpdate` (assets, pool, placement), in the public
set `AmbientParticleSystems`, before transform and visibility propagation.
Games write `ViewerPosition` in `Update`, so placement sees the position of
the current frame. Bevy inserts the command flush between chained systems, so
particles spawned by the pool system are placed in the same frame.

## Configuration

Plain public fields with `Default`, like the other presentation configs.
`size_range` is a tuple as in the issue. `enabled`, `edge_fade`, `drift_speed`
and `seed` are additions to the proposed fields: a switch that frees the pool,
the fade described above, an optional slow drift so the field is not frozen
when the viewer stops, and a way to get a different field. Unusable values
give no particles instead of a panic or NaN transforms.

## Known limits

- Far from the origin, `f32` spacing limits how finely particles can be
  placed (about 1 mm at 10 000 units), as for everything else in the world.
- One field per app. Several fields would need the config to be a component.
- Not compiled, tested or looked at in a window when this was written.
