# Proposal: remove the module cycles

## Intent

`CONTRACT.md` §10 says dependencies between modules point one way, with no
cycles. `tests/module_cycles.rs` still tolerates 20 edges between top-level
modules of `src/` that lie on a cycle (`KNOWN_CYCLE_EDGES`). Issue #234 and
item I3 of the 2026-12-14 audit (`AUDIT.md`) ask to remove them. Two of them
also cross the §10 categories the wrong way: Engine `world` names World Data
`generator`, and Gameplay `items` names the Default Implementation `audio`.

## Scope

Every cycle goes away by moving a few shared types to a module lower in the
graph. Six groups, found by listing the names behind each edge:

| Cycle | Names that close it | Moved to |
|---|---|---|
| `world` ↔ `generator`, `world` ↔ `mesh`, `mesh` → `generator` | `GeneratorSystems`, `MeshSystems`, `PendingChunkMeshes` (used by `world::loading` / `occlusion` for ordering and loading progress) | private module `chunk_pipeline` |
| `mesh` ↔ `render` | `ATTRIBUTE_TEXTURE_LAYER` (read by `render::material`) | `render::material` |
| `items` ↔ `audio`, `player` → `audio` | `SfxEvent`, `SfxRequest`, `PitchedSfxRequest` (written by `DropsPlugin` and the player) | private module `sfx_request` |
| `items` ↔ `interaction` | `VoxelBroken`, `VoxelPlaced` (read by `DropsPlugin` and `SfxPlugin`) | private module `voxel_events` |
| `content` ↔ `items`, and through it `stats`, `player`, `interaction` | `ItemType`, `DefaultItem` (named by `ItemRegistry`) | private module `item_type` (feature `items`) |

Each type keeps every public path it has today through a re-export from its
old module (`voxel_framework::audio::SfxRequest`,
`voxel_framework::items::inventory::ItemType`, …), and the prelude is
unchanged. The new modules are private, so the public module tree gains no
module. The only new public path is
`render::material::ATTRIBUTE_TEXTURE_LAYER`, next to the vertex layout that
reads it.

Then `KNOWN_CYCLE_EDGES` is empty and the test fails on any cycle; §10 holds.

Out of scope: the rest of I4 (splitting large files), the direction of the
edges that are not on a cycle (for example `audio` → `interaction`, Default
Implementation → Gameplay, which is the allowed direction).

## Consumer impact

None. Every name is reachable at the same paths, with the same type (a
re-export is the same type, not a copy). Rustdoc shows each item at its old
path. No system order changes: the system sets are the same types under the
same names.

Additive release (0.16.1).

## Alternatives considered

- **Move the types into existing public modules** (`chunk`, `world`): adds
  public paths such as `world::GeneratorSystems` that read as API, for
  types that only exist to order or connect two modules.
- **Move the item-aware input adapters (`MiningInputPlugin<V, I>`,
  `PlacementInputPlugin<V, I>`) out of `interaction`**: breaks their public
  path; moving the two message types down is enough.
- **Accept some edges with a reason in CONTRACT.md**, as the issue allows:
  no edge needs it, every cycle closes through a message or marker type.

## Rollback

Revert the pull request: the types return to their modules, and the
baseline of the test returns with them.
