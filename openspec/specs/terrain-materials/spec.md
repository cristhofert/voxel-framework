# Terrain Materials Specification

## Purpose

Define how a game registers its own material for a voxel type and how chunk meshes are split and drawn with it (`src/render/`).

Source of truth: this file. Last updated by archive of `issue-27-terrain-materials` on 2026-12-05.

## Requirements

### Requirement: Material of a voxel type
`VoxelType::material()` MUST default to `TerrainMaterialId::DEFAULT`. `TerrainMaterialId` MUST be a plain id the framework does not interpret.

#### Scenario: Existing palette
- GIVEN a voxel type that does not override `material()`
- WHEN its material is read
- THEN it MUST be `TerrainMaterialId::DEFAULT`

### Requirement: Registry
`RenderPlugin<V>` MUST initialize `TerrainMaterials` empty without replacing a resource the game inserted earlier. `register(id, handle)` MUST accept a handle of any Bevy `Material` and replace a previous registration of `id`. `unregister(id)` MUST report whether a material was registered. `ids()` MUST be sorted.

#### Scenario: Register and unregister
- GIVEN an empty registry
- WHEN two ids are registered and one is unregistered
- THEN `contains` MUST hold only for the remaining id

### Requirement: One mesh per material
`generate_chunk_material_meshes` MUST return one mesh per `VoxelType::material()` that has at least one visible face, sorted by id, and together the meshes MUST hold exactly the quads of `generate_chunk_mesh_with_neighbors` at the same step.

#### Scenario: Two materials
- GIVEN a chunk with one voxel of the default material and two separate voxels of another
- WHEN the material meshes are generated
- THEN there MUST be two meshes with 6 and 12 quads

#### Scenario: Empty chunk
- GIVEN an empty chunk
- WHEN the material meshes are generated
- THEN the result MUST be empty

### Requirement: Nothing registered changes nothing
With an empty registry, or for voxel types whose id is not registered, `chunk_mesh_system` MUST put the faces in the chunk's own mesh with the shared chunk material and MUST NOT spawn `ChunkMaterialSection` entities.

#### Scenario: Unregistered id
- GIVEN a chunk with voxels of two materials and an empty registry
- WHEN the chunk is meshed
- THEN the chunk entity MUST hold all the faces and no section MUST exist

### Requirement: Registered materials are drawn by sections
For each registered material with visible faces in a chunk, `chunk_mesh_system` MUST keep exactly one child entity of the chunk with `ChunkMaterialSection { material }`, a mesh with those faces, the registered material component and an `Aabb`. The chunk's own mesh MUST NOT contain those faces. A chunk with geometry MUST have `ChunkRendered`, `Transform` and `Visibility` even when it has no mesh of its own.

#### Scenario: Mixed chunk
- GIVEN a registered material and a chunk with one voxel of it and one of the default material
- WHEN the chunk is meshed
- THEN the chunk MUST hold 24 vertices and one section MUST hold 24 vertices with the registered handle

#### Scenario: Only registered materials
- GIVEN a chunk whose voxels all use a registered material
- WHEN the chunk is meshed
- THEN the chunk MUST have no `Mesh3d` and MUST have `ChunkRendered`

### Requirement: Sections follow edits
A remesh MUST update an existing section in place, despawn a section whose material no longer has visible faces, remove the chunk's own mesh when no unregistered face remains, and despawn every section when the chunk has no geometry. Despawning the chunk MUST despawn its sections.

#### Scenario: Material mined out
- GIVEN a meshed chunk with a section
- WHEN the last voxel of that material is removed and the chunk is remeshed
- THEN the section MUST NOT exist

### Requirement: Registry changes rebuild loaded chunks
When `TerrainMaterials` changes, every section MUST be despawned and every loaded chunk MUST be remeshed, so that newly registered, replaced and unregistered materials take effect without further edits.

#### Scenario: Registered later
- GIVEN a meshed chunk and a material registered afterwards
- WHEN two frames run
- THEN the chunk MUST have a section for it

#### Scenario: Unregistered
- GIVEN a meshed chunk with a section
- WHEN its material is unregistered and two frames run
- THEN the faces MUST be back in the chunk's own mesh
