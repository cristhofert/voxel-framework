# Mesh Specification

## Purpose

Define how chunk mesh requests are scheduled across frames by
`chunk_mesh_system` (`src/mesh/systems.rs`) and how initial loading accounts
for meshing (`src/world/loading.rs`). Mesh geometry itself (greedy meshing,
LOD) is not covered here.

Source of truth: this file. Last updated by archive of `chunk-mesh-budget` on 2026-11-28.

## Requirements

### Requirement: Mesh requests are queued once

Every `ChunkModified` coord MUST enter `PendingChunkMeshes` and MUST leave it
when `chunk_mesh_system` processes it. A coord already waiting MUST NOT be
queued again. A request MUST be kept when the system cannot mesh yet because
the chunk material does not exist.

#### Scenario: Repeated requests

- GIVEN several `ChunkModified` messages for the same chunk in one frame
- WHEN the mesh system runs and does not reach that chunk
- THEN the chunk MUST be waiting exactly once

#### Scenario: Request before the material exists

- GIVEN a `ChunkModified` message and no chunk material yet
- WHEN the mesh system runs, the message expires, and the material is created
- THEN the next run MUST mesh the chunk

### Requirement: The queue reflects pending work

Neighbour remeshes staged by the mesh system MUST be visible in
`PendingChunkMeshes` once `flush_neighbor_remesh_system` has run in the same
frame. A coord whose chunk is no longer loaded MUST leave the queue when it is
reached. While no chunk material exists the queue MUST report
`is_stalled() == true`, MUST keep requests for loaded chunks and MUST drop the
ones for unloaded chunks.

#### Scenario: First mesh next to a loaded neighbour

- GIVEN two adjacent loaded chunks with geometry and a request for the first
- WHEN the mesh system and then the flush system run
- THEN the second chunk MUST be waiting in the queue

#### Scenario: No material

- GIVEN requests for a loaded and an unloaded chunk and no chunk material
- WHEN the mesh system runs
- THEN the queue MUST be stalled, MUST contain the loaded chunk and MUST NOT
  contain the unloaded one

### Requirement: Meshing is bounded per frame

`chunk_mesh_system` MUST build at most `ChunkMeshBudget::max_chunks_per_frame`
meshes per run, and MUST leave the remaining requests queued. A budget of `0`
MUST behave as `1`. Chunks that need no geometry built (all air, no longer
loaded, component not attached yet) MUST NOT count against the budget.
`ChunkMeshBudget::UNLIMITED` MUST mesh every request in the run it arrives.
Without a `ChunkMeshBudget` resource the default budget MUST apply.

#### Scenario: Burst larger than the budget

- GIVEN five chunks with geometry requesting a mesh and a budget of two
- WHEN the mesh system runs three times
- THEN two, four and five chunks MUST have a mesh after each run, and the
  queue MUST be empty at the end

#### Scenario: Unlimited

- GIVEN five requests and `ChunkMeshBudget::UNLIMITED`
- WHEN the mesh system runs once
- THEN all five MUST have a mesh

### Requirement: Nearest chunks first

When more chunks are waiting than the budget allows, the chunks nearest to
`ViewerPosition` MUST be processed first.

#### Scenario: Viewer inside one of the waiting chunks

- GIVEN five waiting chunks in a row, a budget of one, and the viewer inside
  the fourth
- WHEN the mesh system runs
- THEN the fourth chunk MUST be the one meshed

### Requirement: Works without the plugin resources

`chunk_mesh_system` MUST run without `ChunkMeshBudget` and
`PendingChunkMeshes` resources (a game registering the system by hand): the
default budget applies and the backlog MUST survive between frames.
`MeshPlugin` MUST install both resources.

#### Scenario: Hand-registered system

- GIVEN more requests than the default budget and neither resource
- WHEN the system runs twice
- THEN the first run MUST mesh exactly the default budget and the second the
  rest

### Requirement: World readiness waits for meshing

`loading_progress_system` MUST emit `WorldReady` only when the initial region
is loaded and `PendingChunkMeshes` is empty or stalled. Without that resource
only the loaded count applies. `LoadingProgress` MUST keep reporting the loaded
fraction and MAY be `1.0` before `WorldReady`. The system MUST be ordered
after `MeshSystems`.

#### Scenario: Loaded but not meshed

- GIVEN every expected chunk loaded and one chunk waiting for its mesh
- WHEN the loading system runs
- THEN progress MUST be `1.0` and `WorldReady` MUST NOT be emitted; once the
  queue is empty `WorldReady` MUST be emitted

#### Scenario: Stalled queue

- GIVEN every expected chunk loaded and a non-empty, stalled mesh queue
- WHEN the loading system runs
- THEN `WorldReady` MUST be emitted
