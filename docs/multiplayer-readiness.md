# Multiplayer Readiness — Audit & Invariants

> **Status**: voxel-framework does not implement networking and has no plans to.
> This document lists invariants the framework currently satisfies and ones to
> preserve as the codebase evolves, so future multiplayer work (in a downstream
> game, or via a layer added on top) is not blocked by avoidable design choices.
>
> Audited on: 2026-05-08. On 2026-12-06, at 0.13.8, the searches and the
> locations named below were run again and corrected. On 2026-12-07, at
> 0.13.10, the modules added since the first audit were audited by reading:
> `stats`, `content`, `effects`, `lighting/placed.rs`, `chunk`,
> `mesh/systems.rs`, `render/terrain.rs`, the UI (retained HUD, hotbar
> colors, pickup notifications) and the mobs, spawner included. See
> [Audit of 2026-12-07](#audit-of-2026-12-07).

## Why this matters

Voxel multiplayer architectures (lockstep simulation, server-authoritative,
client-prediction with rollback) all share one requirement: given the same
inputs, every machine must produce the same world state. If the framework
introduces non-determinism in the simulation path — random numbers from the
OS, wall-clock reads, unordered map iteration in generator output — that
requirement breaks before the game even gets a packet.

## Invariants currently satisfied

1. **Seeded generation, no OS randomness.** A repo-wide search for
   `thread_rng`, `rand::random`, `rand::rng`, and `fastrand` returned **zero
   hits** in `src/`. All generators are seeded from `WorldConfig::seed: u64`
   (`src/world/config.rs`).
2. **Deterministic noise.** `src/noise/value.rs` defines `hash3(x, y, z, seed) -> f32`
   as a pure MurmurHash3-style finalizer; `value_noise` and `fbm`
   (`src/noise/fbm.rs`) compose `hash3` with explicit per-octave seeds
   (`octave_seed = seed.wrapping_add(i * 7919)`). No external
   noise crates; no global state.
3. **Deterministic asteroid generator.** `src/generator/asteroid.rs`
   derives every asteroid's position, radius, and per-asteroid seed via
   `hash3(i, axis, 0, per_seed)` where `per_seed = config.seed.wrapping_add(i * 97 + 1)`.
   Mineral selection uses three FBM passes with offset
   seeds (`+100`, `+200`, `+300`).
4. **Deterministic terrain generator.** `src/generator/terrain.rs`
   reads `cfg.seed` for heightmap, biome (`seed + 1000`), and per-column
   feature placement via `hash3`.
5. **Pure `ChunkGenerator` / `RegionGenerator`.** Both traits are bounded
   `Send + Sync + 'static` (`src/generator/mod.rs`, `src/generator/region.rs`)
   and the `generate` signature takes only `IVec3` + `&mut Chunk<V>` — no
   Bevy `World`, no `Res`, no `Commands`. Documented in the module docs of
   `src/generator/mod.rs`.
6. **Message-driven mutations.** Voxel changes flow through `ChunkModified`,
   `VoxelBroken`, and `VoxelPlaced` (Bevy 0.18 Message API), declared in
   `src/world/mod.rs`, `src/world/voxel_ops.rs`, `src/world/mining.rs`,
   `src/world/placement.rs`, and consumed by `mesh/systems.rs`,
   `world/occlusion.rs`, `world/persistence.rs`, `fragments/mod.rs`,
   `audio/mod.rs`, `items/mod.rs`. A future replicator can intercept these
   without rewriting the simulation.
7. **Wall-clock free simulation.** A search for `SystemTime::now` and
   `Instant::now` in `src/` returns hits only in test code (a polling
   timeout in the tests of `src/ui/hud.rs`). All time-driven
   behavior uses Bevy's `Time` resource (per-frame delta, also seedable via
   fixed timestep).
8. **Persistence is event-driven, not time-driven.** Binary chunk writes
   key off `ChunkModified` and chunk unload, and only for chunks with unsaved
   changes (`Chunk::is_dirty`, `src/world/persistence.rs`); no timestamps in
   the on-disk format.

## Invariants to preserve

For each new PR, the following must hold in code paths that affect persisted
or replicated state (chunks, voxels, mob positions, inventory):

- **Seeded RNG only.** Use the world seed plus a sub-seed for any randomness.
  Never `thread_rng()` or `rand::random()` in generation, simulation, or
  anything written to disk.
- **No wall-clock in simulation.** `SystemTime::now()` and `Instant::now()`
  are fine for FX timing, telemetry, and unloading idle assets, but never
  for advancing simulation state.
- **Deterministic iteration.** `HashMap` / `HashSet` iteration order is
  unspecified; do not use it for generator output, persisted data, or any
  state cross-replicated. Use `BTreeMap` or sort before serializing. A type
  that derives `Serialize` over a `HashMap` field writes its keys in that
  unspecified order: give it a sorted `snapshot()` and point users to it.
- **Stable entity order is local.** Sorting by `Entity` makes a system
  reproducible within one process, but entity ids are allocated per process;
  do not let them pick replicated outcomes (such as which random draw goes to
  which player) without a game-provided stable id.
- **Pure generators.** `ChunkGenerator::generate` and `RegionGenerator::generate`
  must remain `Send + Sync` and side-effect free. No Bevy `World`, no global
  mutables, no logging that affects state.
- **Message-driven mutations.** Voxel edits of loaded chunks go through one
  path (`VoxelEdits` / `edit_voxel` / `edit_voxels`), which sends
  `ChunkModified`; mining and placement add `VoxelBroken` / `VoxelPlaced`.
  A replicator hooks that path and those messages. `Chunk::set` on a loaded
  chunk bypasses it.

## Player snap-roll animation

`Player::snap_anim` is local-only animation state; it MUST NOT be replicated.
Replicate the resulting `Transform` rotation only. The `SnapRollAnim` struct
drives a visual easing curve toward the next 90-degree lattice point — clients
should animate independently from the authoritative `Transform`. Only the final
rotation (written to `Transform` on animation completion) is authoritative state.

## Known violations / non-issues

| Hit | Location | Status | Rationale |
|---|---|---|---|
| `thread_rng` / `rand::random` / `fastrand` | (none) | NON-ISSUE | Zero hits in `src/`. |
| `SystemTime::now` / `Instant::now` | tests of `src/ui/hud.rs` | NON-ISSUE | Test code only: a timeout while polling asset loading. |
| `f32::partial_cmp(..).unwrap()` | `src/world/collision.rs` (two `min_by`) | NON-ISSUE | Picks the shallowest exit from a voxel among six penetration depths. A depth is NaN only when the position being resolved is already NaN; the panic then stops a state that was broken before. Reviewed by reading on 2026-12-06. |
| `sort_by` with `total_cmp` or string ids | `src/lighting/placed.rs`, `src/stats/mod.rs`, `src/content/mod.rs` | NON-ISSUE | Total orders: `f32::total_cmp` with a position tie-break, or ids compared as strings. |
| `HashMap<IVec3, Entity>` loaded chunks | `ChunkManager` in `src/world/mod.rs` | NON-ISSUE | Local entity cache; iteration order never escapes to disk or wire. |
| `HashSet<IVec3>` pending loads | `ChunkManager` in `src/world/mod.rs` | NON-ISSUE | Set membership only; processed by event-driven streaming. |
| `HashMap<ContentId, …>` drop entries | `BlockDropRegistry` in `src/content/mod.rs` | NON-ISSUE | Lookup by block id; the drops of one block are a `Vec` rolled in order from a seed made of the voxel position. |
| `HashMap<String, Vec<String>>` audio map | `src/audio/mod.rs` | NON-ISSUE | Audio is FX-only, not simulation. |
| `ItemIconPalette<I>` hotbar colors | `src/ui/hotbar/content.rs` | NON-ISSUE | Explicit presentation-only lookup; no inventory mutation, iteration, persistence, or network state. |
| `HashMap<V, [f32; 4]>` voxel palette | `VoxelPalette` in `src/voxel.rs` | NON-ISSUE | Render-side color lookup; not part of authoritative state. |
| `HashSet` in `noise/value.rs` | test code | NON-ISSUE | Only collects distinct hash outputs in a determinism test. |
| Derived `Serialize` over `HashMap` | `StatSet` in `src/stats/mod.rs`, `ActiveEffectSet` in `src/effects/mod.rs` | CAVEAT | The serialized key order changes from one process to the next (`std` hash maps are randomly seeded); the values and a round trip are correct. Use `snapshot()`, which sorts by id, for anything compared, hashed or sent. See the audit of 2026-12-07. |
| Player order and seed of the mob spawner | `mob_spawner_system` in `src/mobs/spawner.rs` | CAVEAT | Seeded (`MobSpawnRules::seed`, separate from `WorldConfig::seed`) and reproducible in one process, but players are ordered by `Entity` and evaluations follow `Update` frame time. See the audit of 2026-12-07. |
| Patrol direction from `Time::elapsed_secs` and `sin`/`cos` | `mob_ai_system` in `src/mobs/mod.rs` | CAVEAT | Mob AI and physics run in `Update` with the frame delta, so mob positions depend on frame timing; `f32` trigonometry is not guaranteed bit-identical across platforms. See the audit of 2026-12-07. |

No real blockers found in the 2026-05-08 audit, nor in the audit of
2026-12-07 below.

## Audit of 2026-12-07

Done by reading the code at 0.13.10, after
`rg -t rust 'HashMap|HashSet'` over the modules below and the repo-wide
searches for OS randomness and wall-clock reads (results unchanged: none in
`src/` outside the test code already listed). No code was changed.

### Findings that need attention

1. **`StatSet` and `ActiveEffectSet` serialize in hash order.** Both derive
   `Serialize`/`Deserialize` directly over a `HashMap` keyed by id
   (`src/stats/mod.rs`, `src/effects/mod.rs`). Both are documented as usable
   as a global `Resource` or an entity `Component`, so a game may serialize
   them for a save or a packet. Serde writes map keys in iteration order,
   which for `std::collections::HashMap` differs between processes: the same
   set produces different bytes on two machines, or on two runs. Reading it
   back gives the same set, so saves are correct, but byte comparisons,
   checksums and diff-based replication are not. Both types already offer
   `snapshot()`, sorted by id; that is the deterministic form. Possible
   follow-up (not done here, it changes the order of the public `iter()`):
   store the values in a `BTreeMap`.
2. **Mob spawner and mob AI are reproducible only locally.**
   `mob_spawner_system` draws from a seeded sequence (`SpawnRng`, built on
   `hash3`) and sorts the players by `Entity` so the draws are reproducible
   for the same inputs in one process. Across machines three things differ:
   `Entity` ids are allocated locally, so the same player can receive another
   player's draws; the evaluation timer and `mob_ai_system` /
   `mob_physics_system` advance with the `Update` frame delta, not a fixed
   timestep; and the patrol direction is
   `sin`/`cos` of a value that includes `Time::elapsed_secs`, and `f32`
   transcendental functions are not guaranteed bit-identical across
   platforms. `MobSpawnRules::seed` is also independent of
   `WorldConfig::seed`: the game sets both. A server-authoritative game that
   runs mobs on the server only is not affected; a lockstep game would have
   to replace these systems.

### Modules reviewed, no issue

| Module | Hash containers | Why it is deterministic where it matters |
|---|---|---|
| `src/stats/` | `StatRegistry` and `StatSet` maps, attributes, tags | Lookups by id; `ensure_registered` inserts per key, independent of order; `iter()` is documented as unspecified; every `snapshot()` sorts by id and turns attributes into a `BTreeMap` and tags into a sorted `Vec`. Only the derived `Serialize` of `StatSet` leaks the order (finding 1). |
| `src/effects/` | `EffectRegistry` and `ActiveEffectSet` maps, attributes, tags | Same pattern as stats. `ActiveEffectSet::tick` updates every instance independently and returns the expired ones sorted by id. Only the derived `Serialize` of `ActiveEffectSet` leaks the order (finding 1). |
| `src/content/` | Block, item and drop registries, attributes, tags | Lookups by id or by voxel/item value; the definitions do not derive `Serialize`, their snapshots are sorted. `drops_for_voxel` reads the drops of one block in registration order, and the block registry forbids two ids on one voxel, so the order of the map cannot change the result. Minor: when several entries are invalid, `validate_blocks` and `validate_items` report whichever they reach first; the error is correct, but which one is reported can vary between runs. |
| `src/lighting/placed.rs` | `PlacedLights` map, two `HashSet`s in `sync_placed_lights` | `select_active_lights` ranks with `f32::total_cmp` and a voxel-position tie-break, so the active set is the same for the same records and viewer. The light entities are spawned in hash order, which only changes local entity ids of presentation entities. `PlacedLights::iter` is documented as "in no particular order"; the records are not saved by the framework, and a game that saves them through `iter` should sort them first. |
| `src/chunk/` | None in code (one doc comment) | Flat `Vec` storage; the binary format writes voxels in index order. |
| `src/mesh/systems.rs` | `HashSet<ChunkCoord>` in `PendingChunkMeshes` | Membership only; the order is a `Vec` in request order, re-sorted by distance (`total_cmp`) when the backlog exceeds the budget. Meshing is presentation. |
| `src/render/terrain.rs` | `TerrainMaterials` map | Lookup by id; `ids()` sorts. Render-only. |
| `src/ui/hud.rs` | Registry, values, asset handles, diagnostics tracker, reconciliation maps | Definitions are sorted by anchor, order and id before resolving and laying out; duplicate entities are resolved by `Entity::to_bits`; diagnostics are emitted in that sorted order; `iter()` is documented as unspecified and `snapshot()` sorts. Presentation-only. |
| `src/ui/mod.rs` | `HashSet<I>` in `PickupNotificationSeen` | Membership only; no iteration is exposed; not persisted. |
| `src/ui/hotbar/content.rs` | `ItemIconPalette` map | Lookup only (already listed above). |

## CI enforcement

`scripts/check-determinism.sh` runs as the **Determinism guard** job of the
Rust CI workflow and as the first step of `scripts/ci-local.sh`. It fails
when:

- `thread_rng`, `rand::random`, `rand::rng`, `fastrand` or `OsRng` appears
  anywhere in `src/`;
- `SystemTime::now` or `Instant::now` appears in `src/generator/`,
  `src/chunk/`, `src/noise/`, `src/world/persistence.rs` or
  `src/items/persistence.rs`.

Comment lines are ignored, so documentation may name the calls. The clock
stays allowed elsewhere, for FX timing and telemetry, as the rules above say.
To protect a new reproducible path, add it to `reproducible_paths` in the
script.

The guard is a grep rather than a Clippy configuration: `disallowed-methods`
in `clippy.toml` applies to the whole crate, where `Instant::now` is
legitimate, and CI does not run Clippy. A custom lint or an `xtask` remains
possible if the grep proves too coarse. A `[lints]` section in `Cargo.toml`
is a separate decision and is not part of this guard.

## Out of scope

- Connection handling, packet serialization, NAT traversal, lobby/matchmaking
- Authority models (server-authoritative vs P2P)
- Anti-cheat, rate limiting, replay protection
- Latency hiding (client-side prediction, lag compensation)

These are game-specific and belong in a network layer above the framework,
not in voxel-framework itself.
