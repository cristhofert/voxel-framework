# Mining data in the registries

Step 2 of #179 (plan in `openspec/changes/block-engine-view/exploration.md`).
`CONTRACT.md` section 7: registries hold game data. How hard a block is, which
tool level it needs, and how strong and fast a tool is are game rules, but
they are trait methods today (`VoxelType::hardness`, `VoxelType::mining_level`,
`ItemType::tool_level`, `ItemType::tool_speed`), and `BlockRegistry` /
`ItemRegistry` hold no such data.

Scope (owner's decision of 2026-12-13: typed fields, removed from the traits):

- `BlockDefinition` gains `hardness` and `mining_level`; `ItemDefinition`
  gains `tool(level, speed)`. `BlockRegistry::hardness_of` /
  `mining_level_of` and `ItemRegistry::tool_of` answer for any value: a
  voxel without a definition has hardness 1.0 and mining level 0, an item
  without one is a bare hand (level 0, speed 1.0).
- The four trait methods are removed.
- Readers move to the registries: `tick_mining` (new `&BlockRegistry<V>`
  argument), `mining_input_system`, `hotbar_to_tool_system`, the crosshair
  raycast adapter, and the world manifest. Each treats a missing registry
  resource as an empty one.
- The built-in palettes keep their numbers through definitions the game
  registers explicitly: `DefaultVoxel::block_definitions()`,
  `DefaultTerrainVoxel::block_definitions()`,
  `DefaultItem::item_definitions()`. No plugin registers them by itself.
- The examples register them.

Affected: `src/voxel.rs`, `src/items/inventory.rs`, `src/content/mod.rs`,
`src/world/mining.rs`, `src/ui/crosshair.rs`, `src/world/manifest.rs`,
examples, README, CHANGELOG, `CONTRACT.md`.

Consumer impact (breaking, 0.15.0):

- Implementations of `VoxelType` / `ItemType` that override the removed
  methods stop compiling (the override has no trait method left).
- Direct callers of `tick_mining` pass the block registry.
- A game that relied on the trait values, including the built-in palettes,
  mines every block in the same time with any tool until it registers
  definitions.
- `world.json` keeps its fields; their values now come from the registries.

## Migration

Move each `hardness` / `mining_level` override into the block definition of
that voxel, and each `tool_level` / `tool_speed` override into the item
definition:

```rust
blocks.register(BlockDefinition::new("stone", MyVoxel::Stone).hardness(3.0).mining_level(1))?;
items.register(ItemDefinition::new("iron_pickaxe", MyItem::IronPickaxe).tool(2, 4.0))?;
```

Games on the built-in palettes register the shipped definitions at startup:

```rust
for definition in DefaultTerrainVoxel::block_definitions() {
    blocks.insert_or_replace(definition);
}
```

Add `VoxelContentPlugin<V>` (and `ItemContentPlugin<I>` with `items`) if the
game did not have them. Calls to `tick_mining` gain the registry argument.

Rollback: revert the PR.
