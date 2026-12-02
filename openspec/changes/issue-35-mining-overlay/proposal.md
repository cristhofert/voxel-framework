# Mining progress overlay on the targeted voxel

Request #35: `MiningState` and `MiningProgress` expose mining progress, but
nothing is drawn on the voxel being mined. A game wants the targeted voxel to
show a few stages of damage, with every color, size and asset its own.

Scope:

- `MiningOverlayPlugin`, an opt-in Default Implementation plugin that keeps
  one overlay entity on the targeted voxel while it is mined.
- `MiningOverlayConfig` resource: `visible`, `stages`, shared `mesh`, `scale`.
- `MiningOverlayStage`: a `StandardMaterial` handle and an optional mesh.
- `MiningOverlay` component on the overlay entity and the
  `MiningOverlaySystems` set.
- Pure functions `mining_overlay_stage` and `mining_overlay_transform`.
- Out of scope: artwork of any kind, custom `Material` types, stages with
  uneven progress ranges, per-face overlays limited to exposed faces, overlays
  for the 2×2 patch neighbors of the input adapter, any change to the chunk
  mesh, the vertex format, the mesher or the chunk material.

Consumer impact: additive. `MiningPlugin`, `tick_mining`, `stop_mining`,
`MiningState` and `MiningProgress` are unchanged. The plugin is not added to
`VoxelCorePlugin` or `VoxelPlugin`, and with its default config (no stages) it
draws nothing.

Affected modules: `src/world/mining_overlay.rs` (new), `src/world/mod.rs`,
`src/plugin_category.rs`, `src/prelude.rs`.

Rollback: revert the change, or do not add the plugin.

Substantial because it adds a public plugin and public types. SDD files are
maintained directly because the referenced SDD skills are not installed in
this environment.
