# Single-voxel mining by default

Closes #173 (audit of 2026-12-11, finding C2). `MiningInputPlugin<V, I>`
runs `mining_input_system`, which always breaks three more voxels after the
primary one, forming a 2×2 square on the struck face. A game cannot turn it
off, and the reach is the constant `INTERACTION_REACH`.

`CONTRACT.md` section 5 says mining breaks one voxel and a larger area is the
opt-in `AreaMiningPlugin`.

Scope:

- `mining_input_system` breaks exactly one voxel per completed mining action.
- New `AreaMiningPlugin` (Gameplay, in no bundle) inserts an
  `AreaMiningConfig { size }` resource. While that resource exists, the input
  adapter also breaks the other voxels of a `size × size` square on the
  struck face. Each extra voxel is checked against the tool level, and
  `VoxelBroken` / `ChunkModified` are sent for each one that breaks.
- Extra voxels with hardness `0.0` (unbreakable) are no longer broken by the
  area: the 2×2 patch broke them, as the verify report of
  `mining-data-in-registries` noted and left to this issue.
- `MiningConfig::reach` (default `6.0`, equal to `INTERACTION_REACH`) is the
  raycast distance of the mining adapter. Owner's decision of 2026-12-13:
  the reach of mining is configuration; placement keeps the constant.
- The area also follows a primary voxel that breaks on its first frame (the
  old code missed that case).

Out of scope: the mouse button (#181), placement reach (#174 decision),
partial progress on focus loss (#195).

Affected: `src/interaction/mining.rs`, `src/interaction/mod.rs`, `src/prelude.rs`,
`src/plugin_category.rs`, `src/ui/pause_menu.rs` and
`tests/integration_tests.rs` (struct literals), README "Mining", CHANGELOG,
`CONTRACT.md` section 5.

Consumer impact (breaking, 0.15.0):

- The input adapter breaks one voxel instead of four.
- `MiningConfig` gains a public field: struct literals need `reach` or
  `..Default::default()`.

## Migration

A game that wants the old behavior adds the plugin with a 2×2 size:

```rust
app.add_plugins(AreaMiningPlugin::new(2));
```

Rollback: revert the PR. No persistence format changes.
