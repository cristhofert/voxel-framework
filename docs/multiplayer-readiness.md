# Multiplayer Readiness — Audit & Invariants

> **Status**: voxel-framework does not implement networking and has no plans to.
> This document lists invariants the framework currently satisfies and ones to
> preserve as the codebase evolves, so future multiplayer work (in a downstream
> game, or via a layer added on top) is not blocked by avoidable design choices.
>
> Audited on: 2026-05-08. On 2026-12-06, at 0.13.8, the searches and the
> locations named below were run again and corrected. That was not a new
> audit: the modules added since the audit (`stats`, `content`, `effects`,
> `lighting`, the mob spawner, the retained HUD) were not reviewed for
> iteration order or other sources of non-determinism.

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
  state cross-replicated. Use `BTreeMap` or sort before serializing.
- **Pure generators.** `ChunkGenerator::generate` and `RegionGenerator::generate`
  must remain `Send + Sync` and side-effect free. No Bevy `World`, no global
  mutables, no logging that affects state.
- **Message-driven mutations.** Voxel changes go through `ChunkModified` /
  `VoxelBroken` / `VoxelPlaced`. Direct `Chunk::set` from input handlers is
  acceptable for single-player; replicators wrap the messages.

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
| `HashMap<u8, …>` drop entries | `DropTable` in `src/items/drops.rs` | NON-ISSUE | Lookup by voxel byte; the entries of one byte are a `Vec` rolled in order from a seed made of the voxel position. |
| `HashMap<String, Vec<String>>` audio map | `src/audio/mod.rs`, `src/world/manifest.rs` | NON-ISSUE | Audio is FX-only, not simulation. |
| `ItemIconPalette<I>` hotbar colors | `src/ui/hotbar/content.rs` | NON-ISSUE | Explicit presentation-only lookup; no inventory mutation, iteration, persistence, or network state. |
| `HashMap<V, [f32; 4]>` voxel palette | `VoxelPalette` in `src/voxel.rs` | NON-ISSUE | Render-side color lookup; not part of authoritative state. |
| `HashSet` in `noise/value.rs` | test code | NON-ISSUE | Only collects distinct hash outputs in a determinism test. |

No real blockers found in the 2026-05-08 audit. `HashMap` and `HashSet` are
also used in `src/stats/`, `src/content/`, `src/effects/`, `src/lighting/placed.rs`,
`src/chunk/`, `src/mesh/systems.rs`, `src/render/terrain.rs` and the UI, none
of which that audit covered.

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
