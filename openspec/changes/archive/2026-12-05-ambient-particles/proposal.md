# Ambient particle tool

Request #33: `fragments` only spawns debris when a voxel breaks, with gravity.
A game in open space has nothing nearby that shows the viewer is moving, and
wants a few small specks suspended around the camera that stream past with
movement. The framework provides the tool; every value stays in the game.

Scope:

- `AmbientParticlesPlugin` (Default Implementation) in a new `particles`
  module, with `AmbientParticlesConfig { enabled, count, volume_radius,
  size_range, color, shape, edge_fade, drift_speed, seed }`.
- `AmbientParticleShape` (`Cube`, `Sphere`, `Custom(Handle<Mesh>)`),
  `AmbientParticle` component, `AmbientParticleAssets` resource,
  `AmbientParticleSystems` set.
- Placement as pure functions: `ambient_particle_state`,
  `ambient_particle_size`, `AmbientParticleState`.
- Out of scope: textures or billboards, per-particle color, emitters at a
  world position, collision with voxels, several independent fields, adding
  the plugin to `VoxelCorePlugin` or `VoxelPlugin`.

Consumer impact: additive and opt-in. Nothing changes for a game that does not
add the plugin. `FragmentPlugin` is not modified.

Affected modules: `src/particles/` (new), `src/lib.rs`, `src/prelude.rs`,
`src/plugin_category.rs`, `README.md`, `CHANGELOG.md`.

Rollback: revert the change, or do not add the plugin.

Substantial because it adds a public plugin and public types. SDD files are
maintained directly because the referenced SDD skills are not installed in
this environment.
