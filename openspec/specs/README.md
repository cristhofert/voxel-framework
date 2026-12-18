# `openspec/specs/` — Accepted Specifications

This directory is the **source of truth** for the spec'd behavior of `voxel-framework`. Each subdirectory is a **capability** (a coherent slice of public surface area), and each `spec.md` inside it states the requirements that capability must satisfy, in Given/When/Then form with RFC 2119 keywords (MUST, SHALL, SHOULD, MAY).

Specs in this directory are **accepted** — they were merged here when the originating change was archived, after it was implemented, verified and released.

## Capability layout

We do not pre-create empty specs: a capability folder appears when the first change that specifies it is archived, so the folders in this directory are the list of specified capabilities. Most capabilities follow a module of `src/`:

| Capability | Module | What it covers |
|---|---|---|
| `chunk` | `src/chunk/` | Chunk layout, coords, persistence binary format |
| `mesh` | `src/mesh/` | Greedy meshing invariants, LOD thresholds, neighbor awareness |
| `generator` | `src/generator/` | `ChunkGenerator<V>` / `RegionGenerator<V>` traits, MultiGenerator dispatch |
| `world` | `src/world/` | Streaming, raycast, collision, mining, placement, occlusion |
| `render` | `src/render/` | Shared `StandardMaterial`, `ChunkMaterial`, vertex colors |
| `items` | `src/items/` | Inventory, hotbar, drops, pickup (gated behind `items` feature) |
| `crafting` | `src/crafting/` | Recipe registry, item consumption (gated behind `crafting` feature) |
| `mobs` | `src/mobs/` | Mob AI, damage, pathing (gated behind `mobs` feature) |
| `player` | `src/player/` | 6DOF jetpack, capsule collision, health/effects/respawn |
| `persistence` | `src/world/persistence.rs`, `src/items/persistence.rs` | World/item save format compatibility |
| `audio` | `src/audio/` | `SfxPlugin`, `SfxEvent`, `SfxRequest` |
| `ui` | `src/ui/` | Crosshair, loading screen, hotbar UI, pickup notifications, pause menu |

A capability that is narrower than a module gets its own folder (for example `skybox`, `lighting`, `edge-chamfer`, `mining-overlay`). A module without a folder here has no formal spec yet; its rustdoc is the contract.

## How specs are created and updated

Don't edit files here outside the archive step. The flow is:

1. A change creates **delta specs** in `openspec/changes/<change>/specs/<capability>/spec.md`.
2. After the change is released, whoever archives it appends the requirements of each delta to `openspec/specs/<capability>/spec.md` and updates the `Last updated by archive of ...` line of that file.
3. `README.md` and the changelog fragment (`changelog.d/`, collected into `CHANGELOG.md` at release) are written in the pull request of the change itself, not at archive time.

The steps are in [`docs/sdd/workflow.md`](../../docs/sdd/workflow.md#archiving).

## Existing audited docs

`docs/multiplayer-readiness.md` is an audit against the live code — it documents invariants that the framework currently satisfies. It can serve as a reference for spec wording until a `multiplayer` capability is formally drafted.
