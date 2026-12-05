# Edge Chamfer Specification

## Purpose

Define the optional chamfer the mesher adds on convex exposed edges (`src/mesh/`), and the default that keeps meshes unchanged.

Source of truth: this file. Last updated by archive of `issue-28-edge-chamfer` on 2026-12-05.

## Requirements

### Requirement: Off by default
`MeshPlugin<V>` MUST initialize `MeshConfig` with `edge_chamfer: None` without replacing a resource the game inserted earlier. With `None`, or a width that is zero, negative or not finite, the mesher MUST produce the same mesh as without the config. A width above `0.5` MUST be treated as `0.5`.

#### Scenario: Default
- GIVEN one voxel and the default config
- WHEN the chunk is meshed
- THEN the mesh MUST have 24 vertices

### Requirement: Convex edges only
With a chamfer width, the edge between two faces of a voxel MUST be cut when the voxel is solid and opaque and both voxels in front of the two faces draw nothing, and MUST NOT be cut otherwise. Faces that are coplanar neighbors MUST still merge.

#### Scenario: Lone voxel
- GIVEN one voxel and a chamfer of 0.2
- WHEN the chunk is meshed
- THEN the mesh MUST have 216 vertices, lie inside the voxel and enclose less than its volume

#### Scenario: Flat slab
- GIVEN an 8×1×8 slab and a chamfer
- WHEN the chunk is meshed
- THEN the mesh MUST have 216 vertices

#### Scenario: Solid neighbor chunk
- GIVEN a voxel on the chunk floor and a solid chunk below
- WHEN the chunk is meshed with a chamfer
- THEN its bottom edges MUST NOT be cut

### Requirement: Closed surface
A chamfered mesh MUST remain a closed surface seen from outside: every triangle MUST face along its vertex normal, vertex normals MUST be unit length, and the mesh MUST have no gap where a chamfer ends against another voxel or at a chunk border.

#### Scenario: Stairs
- GIVEN two voxels side by side with a third on top of one
- WHEN the chunk is meshed with a chamfer
- THEN the area vectors of all triangles MUST add up to zero

#### Scenario: Irregular shape
- GIVEN a blob with overhangs, holes and diagonal contacts
- WHEN the chunk is meshed with a chamfer
- THEN the area vectors of all triangles MUST add up to zero

### Requirement: Level of detail
Meshes at a step greater than 1 MUST NOT be chamfered.

#### Scenario: LOD 1
- GIVEN a chamfer width
- WHEN a chunk is meshed at step 2
- THEN the mesh MUST equal the one without the config in vertex count

### Requirement: Terrain materials
Each material mesh MUST be chamfered by the same rules, and the meshes of all materials together MUST form a closed surface.

#### Scenario: Two materials side by side
- GIVEN two touching voxels of different materials and a chamfer
- WHEN the material meshes are generated
- THEN the area vectors of the triangles of both meshes MUST add up to zero

### Requirement: Config changes rebuild loaded chunks
When `MeshConfig` changes, every loaded chunk MUST be remeshed.

#### Scenario: Turned on and off at runtime
- GIVEN a meshed chunk with one voxel
- WHEN `edge_chamfer` is set and two frames run, then cleared and two frames run
- THEN the mesh MUST have 216 and then 24 vertices
