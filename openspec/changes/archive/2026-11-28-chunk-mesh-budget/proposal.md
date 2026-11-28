# Bound chunk meshing per frame

While the initial region loads, the loading bar advances in jerks and the
window stops responding for moments (maintainer report, 2026-11-28; a consumer
had reported multi-second frozen updates in debug builds earlier).

Measured headless (the ignored `load_pacing_probe` test in `tests/integration_tests.rs`, dev profile, 4,224 chunks in
a 160-unit sphere):

- Generation alone never takes more than 5 ms of a frame, even when 730
  chunks finish in the same frame. It runs on worker threads.
- With `MeshPlugin`, a solid terrain world has frames of 800 ms and 360 ms:
  up to 3,000 chunks become available in one frame and `chunk_mesh_system`
  meshes all of them, on the main thread, before the frame can end.
- Occlusion adds nothing measurable.

Scope:

- `ChunkMeshBudget`: a bound on meshes built per frame.
- `PendingChunkMeshes`: the queue of chunks waiting for a mesh; nearest to the
  viewer first when there is a backlog.
- `MeshSystems`: system set for the meshing systems.
- `WorldReady` waits for the mesh queue to be empty.
- Out of scope: meshing on worker threads, a budget for chunk registration,
  a time-based budget, changing `LoadingProgress`.

Consumer impact: additive API. `chunk_mesh_system` and
`loading_progress_system` gain optional system parameters, which does not
affect code that registers them with `add_systems`. Behavior changes:

- Meshes for a freshly loaded region appear over several frames instead of
  one. The whole region takes longer to be fully meshed (3.5 s instead of
  2.4 s in the measurement) in exchange for short frames.
- `WorldReady` arrives later: after meshing has caught up.
- `ChunkMeshBudget::UNLIMITED` restores one-frame meshing.

Affected modules: `src/mesh/systems.rs`, `src/mesh/mod.rs`,
`src/world/loading.rs`, `src/prelude.rs`.

Rollback: revert the change, or insert `ChunkMeshBudget::UNLIMITED`. No data
format is involved.

This is a substantial change (system behavior and wiring, new public types).
SDD files are maintained directly because the referenced SDD skills are not
installed in this environment.
