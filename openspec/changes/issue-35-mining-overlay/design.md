# Design

## Reads `MiningState`, changes nothing in mining

Mining is a set of pure functions the game calls itself. Everything the
overlay needs is already public on `MiningState`: `target` (chunk coordinate
and local index) and `progress`. `tick_mining` sets them and clears `target`
on the break frame, and `stop_mining` clears it on release. So no field or
message was added, and `src/world/mining.rs` is untouched.

`MiningProgress` was not used. It carries only a world position and no "mining
stopped" signal, so the overlay would need a timeout or a second source to
know when to disappear. Polling the resource gives both the target and its
absence.

## `PostUpdate`, before transform propagation

The game calls `tick_mining` from its own `Update` systems, in an order the
framework does not know. Running in `PostUpdate` guarantees the overlay sees
the state of the same frame without asking the game to order anything, and
running before `TransformSystems::Propagate` and the visibility systems (the
same constraints as `DropVisualPlugin`) makes a new overlay render in the
frame it is spawned. `MiningOverlaySystems` is public so a game can order its
own systems around it.

## One separate entity

The overlay is one entity with `Mesh3d`, `MeshMaterial3d<StandardMaterial>`,
`Transform` and the `MiningOverlay` marker. It is spawned when there is
something to draw, updated in place when the target or stage changes, and
despawned otherwise. Chunk entities, the mesher, the vertex format and
`ChunkMaterial` are not involved; other changes own those.

Components are written only when their value differs, so change detection on
the overlay fires on stage and target changes, not every frame.

The default mesh is a cube one voxel wide. It covers all six faces; faces that
touch solid neighbors are hidden by the depth buffer. Limiting the overlay to
exposed faces would need chunk queries generic over `V`; it is out of scope,
and a game can supply its own mesh. `scale` (default `1.002`) pushes the cube
just outside the voxel faces to avoid depth fighting; a game can instead use
`depth_bias` on its materials and set `scale` to `1.0`.

The default cube is created lazily, the first time it is needed, from
`Option<ResMut<Assets<Mesh>>>` and kept in a `Local`. The plugin therefore
needs `Assets<Mesh>` only when no mesh is configured, and headless apps
without assets do not panic.

## Stages are materials; the split is even

The framework ships no artwork, so the default has no stages and draws
nothing. A stage is a `StandardMaterial` handle plus an optional mesh. The
config holds a `Vec` of stages and progress is split evenly across them in
`mining_overlay_stage`, a pure function that is also public so sound or UI can
use the same stages. Per-stage thresholds were left out: the break time is
already the game's (`MiningConfig`, hardness, tool speed), and a game that
wants a stage to last longer can repeat its material.

A generic `MiningOverlayPlugin<M: Material>` was considered and left out; it
would make the config generic too. A game with a custom material can skip the
plugin and reuse `mining_overlay_stage` and `mining_overlay_transform`.

## Known limits

- An unbreakable target (hardness `0.0`) keeps progress at zero, so the first
  stage stays visible while it is targeted through `tick_mining`.
- The input adapter also breaks the 2×2 patch neighbors when the primary voxel
  breaks; only the primary voxel is in `MiningState`, so only it gets an
  overlay.
- The overlay casts shadows like any mesh. A game can add a shadow marker or
  render layers to the entity from a system that queries
  `Added<MiningOverlay>`.
