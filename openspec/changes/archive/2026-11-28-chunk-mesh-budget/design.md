# Design

## Where to put the bound

In `chunk_mesh_system`, not in the generator's poll system. Registration is
cheap (measured: 5 ms for 730 chunks); meshing is the cost. Bounding at the
mesh system also covers the other bursts that never pass through the
generator: LOD ring changes while moving fast and neighbour remesh cascades.

## Count, not time

The budget is a number of meshes per frame. A time budget (stop after N ms)
adapts to the machine and the chunk, but needs `Instant::now` on a hot path
and `docs/multiplayer-readiness.md` records the invariant that `src/` has no
wall-clock reads. Meshing is presentation, not simulation, so the invariant
could be relaxed, but that is a separate decision. A count is deterministic
and testable; the cost is that the default cannot be right for every machine,
so it is configurable and `UNLIMITED` exists.

Only chunks that reach the mesher count. In an asteroid field most chunks are
air; counting them made loading take 4.9 s instead of 1.4 s in the probe for
no benefit. To keep them cheap, the all-air check now happens before LOD
clamping and neighbour border gathering, which were wasted work for chunks
without geometry. Cheap chunks still have an allowance (16 per unit of budget)
so a frame cannot be spent walking an unbounded backlog.

## Default of 64

Probe, solid terrain, dev profile (`opt-level = 1`):

| Budget | Longest frame | All meshes built after |
|---|---|---|
| unlimited | 821 ms | 2.4 s |
| 256 | 117 ms | 3.0 s |
| 128 | 76 ms | 3.4 s |
| 64 | 54 ms | 3.5 s |
| 32 | 33 ms | 4.6 s |

64 removes the frozen frames without doubling the load time. Release builds
mesh several times faster, where 64 leaves headroom; a game that wants the
shortest possible load can raise it.

## The queue

`PendingChunkMeshes` holds coords in a `Vec` plus a `HashSet` for
deduplication. Requests are merged before any early return, which also fixes
requests being dropped when the chunk material did not exist yet (the system
returned before reading its messages, and messages expire after two frames).

When the backlog exceeds the budget it is sorted by distance to the viewer
each frame. For the initial sphere that is about 4,000 distance comparisons
per frame, far below one mesh. When everything fits, nothing is sorted and
requests are handled in arrival order as before.

The system takes `Option<ResMut<PendingChunkMeshes>>` and falls back to a
`Local` queue, and `Option<Res<ChunkMeshBudget>>` falling back to the default.
A game that registers `chunk_mesh_system` by hand keeps working without
adding resources. The resource form exists so other systems can see the
backlog.

## Readiness

With a budget, chunks exist without a mesh for some frames. `WorldReady`
firing on "all chunks loaded" would hide the loading screen while terrain is
still appearing, so it now also requires an empty queue. To make that check
exact, the loading system is ordered after the new `MeshSystems` set: by the
time it runs, this frame's requests are already in the queue. Ordering against
the set is a no-op when `MeshPlugin` is absent.

`LoadingProgress` keeps its meaning (loaded fraction). Folding the queue into
it would make the value go backwards when neighbour remeshes requeue chunks.

## Neighbour remeshes and a stalled queue

Two cases would make "the queue is empty" lie, both found in review:

- A chunk's first mesh stages remeshes for its neighbours in
  `PendingNeighborRemesh`; `flush_neighbor_remesh_system` turns them into
  messages that the mesh system only reads next frame. In between the queue
  looked empty. The flush system now also pushes the coords into the queue.
- Without a chunk material nothing can be meshed, so the queue never drains
  and `WorldReady` would never fire in a headless app that adds `MeshPlugin`.
  The queue records that it is stalled, readiness ignores a stalled queue, and
  coords of unloaded chunks are dropped so the backlog stays bounded.

## Known limits
- A voxel edit on a chunk border requests two remeshes. With a very small
  budget, or during a backlog, they can land on different frames.

- Meshing still runs on the main thread; the budget spreads it, it does not
  make it cheaper.
- The default is tuned on one machine in the dev profile.
- A chunk stays unmeshed for a few frames after loading. Collision uses chunk
  data, not meshes, so the player can stand on terrain that is not drawn yet.
- Not verified in a real window: GPU upload cost per mesh is not part of the
  headless measurement.
