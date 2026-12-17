# Design: remove the module cycles

## The graph after the change

Edges that close each cycle today, and where they go:

| Today | After |
|---|---|
| `world` → `generator` (`GeneratorSystems`) | `world` → `chunk_pipeline` |
| `world` → `mesh` (`MeshSystems`, `PendingChunkMeshes`) | `world` → `chunk_pipeline` |
| `mesh` → `generator` (`GeneratorSystems`) | `mesh` → `chunk_pipeline` |
| `render` → `mesh` (`ATTRIBUTE_TEXTURE_LAYER`) | gone: defined in `render::material`, `mesh` re-exports it (`mesh` → `render` already exists) |
| `items` → `audio`, `player` → `audio` (`SfxEvent`, `SfxRequest`) | `items` / `player` → `sfx_request` |
| `items` → `interaction` (`VoxelBroken`) | `items` → `voxel_events` |
| `content` → `items` (`ItemType`, `DefaultItem`) | `content` → `item_type` |

The edges kept are not on a cycle any more: `generator` → `world`,
`mesh` → `world` / `render`, `audio` → `interaction` / `items`,
`interaction` → `content` / `items` / `player`, `items` → `content` /
`player`, `player` → `stats`, `stats` → `content`. The new modules name no
other module of the graph except `chunk` (coordinates) and `voxel`, which
are leaves.

## New private modules

All four are declared `mod x;` (not `pub`) in `src/lib.rs`. A public item
of a private module is reachable only through the re-exports, and rustdoc
inlines it at the re-export, so the documentation pages stay where they
are.

- `src/chunk_pipeline.rs`: `GeneratorSystems`, `MeshSystems`,
  `PendingChunkMeshes` with its `impl`. Its methods used only by the mesh
  systems (`push`, `prioritize`, the stall flag) become `pub(crate)`.
  Re-exported from `generator` (`GeneratorSystems`), `mesh` and
  `mesh::systems` (`MeshSystems`, `PendingChunkMeshes`).
- `src/sfx_request.rs`: `SfxEvent` with its `impl`, `SfxRequest`,
  `PitchedSfxRequest` with its `impl`. Re-exported from `audio`.
- `src/voxel_events.rs`: `VoxelBroken`, `VoxelPlaced`. Re-exported from
  `interaction`, `interaction::mining` (`VoxelBroken`) and
  `interaction::placement` (`VoxelPlaced`).
- `src/item_type.rs`, `#[cfg(feature = "items")]`: `ItemType` and
  `DefaultItem` with its `impl`. Re-exported from `items::inventory` (and
  so `items`, which glob re-exports it).

`ATTRIBUTE_TEXTURE_LAYER` moves to `render::material` as a public const;
`mesh::greedy` imports it, and `mesh` keeps re-exporting it.

Doc comments move with the items. Relative intra-doc links in them
(`super::…`, bare names of the old module) are rewritten as `crate::…`
paths; `cargo doc` with `-D warnings` checks them.

## Tests

- `tests/module_cycles.rs`: `KNOWN_CYCLE_EDGES` becomes empty. The test
  keeps the constant (empty) so the mechanism and its message stay; the
  module doc says the graph has no cycle.
- `tests/prelude_surface.rs` gets a test that imports each moved type at
  its old non-prelude path, compiled in every feature lane (the `items`
  ones under `#[cfg(feature = "items")]`). It is the scenario "Moved types
  keep their paths".
- Unit tests move with the code they test when they test only it; tests
  that exercise a plugin stay in the plugin's module.

## Documents

- `CONTRACT.md` §10: the cycle rule becomes **Holds**.
- `openspec/specs/architecture/spec.md` through the delta.
- `CONTRIBUTING.md` module map: the four internal modules next to
  `atomic_write` / `profile`.
- `AUDIT.md` stays a snapshot of the audit, as for the other items.
- `CHANGELOG.md` `[Unreleased]`: one Changed entry (no API change).
