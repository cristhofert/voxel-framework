# Design

## The id belongs to the voxel type, the material to the game

`VoxelType::material()` returns a `TerrainMaterialId`, a plain number the
framework does not interpret. The registry maps ids to material handles. The
voxel palette stays free of asset handles, so it remains `Copy`, hashable and
usable on the generator threads.

## Type-erased registry

`TerrainMaterials::register<M: Material>(id, Handle<M>)` stores a closure that
inserts `MeshMaterial3d<M>` on an entity. The mesh system never names `M`, so
any material type works without making `MeshPlugin` or `RenderPlugin` generic
over it. The game adds `MaterialPlugin::<M>` for its own types.

## Unregistered ids stay in the chunk's own mesh

The mesh system routes a voxel to `Some(id)` only when `id` is registered;
every other voxel goes to `None`, the chunk's own mesh, drawn with the shared
chunk material exactly as before. Consequences:

- A game that registers nothing has the same entities and meshes as before,
  and every existing test of the mesh system holds unchanged.
- A typo in an id degrades to the shared material instead of a hole.
- Registering `TerrainMaterialId::DEFAULT` is the way to replace the shared
  material for everything.

## One child entity per registered material

Bevy draws one material per entity, so each registered material present in a
chunk is a child entity with `ChunkMaterialSection`, `Mesh3d`, the material
component and the chunk-sized `Aabb`. Being children gives, with no extra
code: the chunk's transform, the chunk's visibility (occlusion culling writes
`Visibility` on the chunk) and despawn with the chunk on unload.

The chunk entity keeps `Transform`, `Visibility`, `ChunkRendered` and
`ChunkLod` whenever it has any geometry, even when all of it is in sections
and it has no `Mesh3d` of its own. `ChunkRendered`, not `Mesh3d`, now decides
between the first-time and the update path.

A remesh updates a section's mesh asset in place, spawns sections for
materials that appeared and despawns those whose material left the chunk.

## Merging and LOD

Quads already merge only within one voxel type and state, and a material is a
function of the voxel type, so merging never crosses a material and the merge
key does not change. The builder writes each quad into the buffers of its
material. Sections are meshed in the same pass and at the same LOD step as the
chunk.

## Registry changes

A section keeps the material component it was spawned with, and which faces go
where depends on the registered ids. `terrain_materials_changed_system` reacts
to a changed registry by despawning every section and staging every loaded
chunk for a remesh. It is the simple, correct answer for something that
happens at startup or on a settings change; it is not meant for per-frame
edits.

## Known limits

- One more mesh and draw call per registered material present in a chunk.
- The material is per voxel type, not per face or per state byte.
- No ordering between transparent sections beyond what Bevy does per entity.
- Ambient occlusion and face culling are unchanged; a face between two
  materials is culled as between any two opaque voxels.
- Sections use the same vertex layout as the chunk mesh. A custom material
  that reads `ATTRIBUTE_TEXTURE_LAYER` must declare it in its `specialize`.
