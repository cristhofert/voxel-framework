# Terrain materials defined by the game and assigned per voxel type

Request #27: a chunk is drawn with one shared material, and a voxel type can
only contribute a color. A game wants its terrain materials (rendering
materials: how a surface responds to light) to differ from each other and
wants to decide itself what a material is.

Scope:

- `TerrainMaterialId(u16)` and `VoxelType::material()`, defaulted to
  `TerrainMaterialId::DEFAULT`.
- `TerrainMaterials` resource, initialized by `RenderPlugin<V>`: the game
  registers a `Handle<M>` of any Bevy `Material` per id.
- The mesher can return one mesh per material
  (`generate_chunk_material_meshes`).
- `chunk_mesh_system` draws each registered material present in a chunk with
  a child entity marked `ChunkMaterialSection`; other faces stay in the
  chunk's own mesh with the shared chunk material.
- `terrain_materials_changed_system` rebuilds loaded chunks when the registry
  changes.
- `examples/terrain_materials.rs`.
- Out of scope: any change to the vertex format, to `ChunkMaterial`, its
  shader or the texture-array path; per-face (rather than per voxel type)
  materials; transparency sorting between sections; a material chosen by the
  voxel state byte; chamfered edges (#28) and the exposed-face record (#29).

Consumer impact: additive for games. `VoxelType` gains a defaulted method.
With nothing registered the entities, meshes and draw calls are the same as
before. `chunk_mesh_system` has three more parameters, which matters only to
code that calls it as a plain function.

Affected modules: `src/voxel.rs`, `src/mesh/greedy.rs`, `src/mesh/neighbor.rs`,
`src/mesh/systems.rs`, `src/mesh/mod.rs`, `src/render/terrain.rs` (new),
`src/render/mod.rs`, `src/prelude.rs`.

Rollback: revert the change, or register nothing.
