# Drops from the block drop registry

Step 3 of #179 (plan in `openspec/changes/block-engine-view/exploration.md`).
`CONTRACT.md` section 7: registries hold game data, drops included. Today
`DropsPlugin<I>` reads `DropTable<I>`, keyed by voxel byte, and a voxel with
no entry drops "the item with the same byte" (`I::from_byte`). The
`BlockDropRegistry<I>` the game can fill is read by nothing unless the game
copies it into a `DropTable` (`to_drop_table` / `apply_to_drop_table`).

Scope (owner's decisions of 2026-12-13):

- `DropsPlugin<I>` becomes `DropsPlugin<V, I>`: on `VoxelBroken` it resolves
  the voxel byte to the voxel value, the voxel to its block definition
  (`BlockRegistry<V>`), and the block id to its drops
  (`BlockDropRegistry<I>`). It initializes an empty `BlockDropRegistry<I>`
  when the game has none.
- A block without drop definitions, or a voxel without a block definition,
  drops nothing. The byte-identity fallback goes.
- `DropTable`, `DropTableEntry`, `BlockDropRegistry::to_drop_table`,
  `apply_to_drop_table` and `BlockDropDefinition::to_drop_table_entry` are
  removed. The deterministic roll (chance, count in range, seeded by the
  world position) moves to `BlockDropRegistry::drops_for_voxel`, with the
  same results for the same inputs.
- `BlockDropRegistry::replace_drops(block_id, drops)` replaces a block's
  drops, as `DropTable::replace_entries` did.
- The terrain palette keeps the drops it had through the fallback, as
  definitions the game registers: `DefaultItem::terrain_block_drops()`
  (block ids of `DefaultTerrainVoxel::block_definitions()`).
- The world manifest's `drop_overrides` come from the registries.
- `minetest`, `drops`, `content_definitions` and the docs move to the
  registries.

Affected: `src/items/drops.rs`, `src/content/mod.rs`, `src/world/manifest.rs`,
`src/items/death_drops.rs` and `drop_visuals.rs` (tests), `src/prelude.rs`,
examples, README, `docs/drops.md`, `docs/architecture.md`,
`docs/multiplayer-readiness.md`, CHANGELOG, `CONTRACT.md`.

Consumer impact (breaking, 0.15.0):

- `DropsPlugin::<I>::new()` becomes `DropsPlugin::<V, I>::new()`.
- Code that writes `DropTable` stops compiling.
- Blocks that dropped through the byte identity drop nothing until the game
  registers their drops.

## Migration

Register each block with `VoxelContentPlugin<V>` and its drops with
`BlockDropContentPlugin<I>`:

```rust
blocks.register(BlockDefinition::new("stone", MyVoxel::Stone))?;
drops.register_drop("stone", BlockDropDefinition::fixed(MyItem::Cobblestone, 1));
```

Each `DropTable::register(byte, item, min, max)` becomes a `register_drop`
on the id of the block with that byte, with `BlockDropDefinition::new(item,
DropCount::range(min, max))` (and `.with_chance(..)`). Blocks that relied on
the identity need an explicit drop. Games on `DefaultTerrainVoxel` and
`DefaultItem` register `DefaultTerrainVoxel::block_definitions()` and
`DefaultItem::terrain_block_drops()`.

Rollback: revert the PR.
