# Place the held item

Step 4 of #179 (plan in `openspec/changes/block-engine-view/exploration.md`);
closes #174 (audit finding C2). `PlacementInputPlugin<V>` places
`V::from_byte(hotbar.selected + 1)`: the inventory is ignored, placement is
infinite, and the voxel depends on the order of voxel bytes.

Scope (owner's decisions of 2026-12-13):

- The item → voxel association is game data in the item registry:
  `ItemDefinition::places(voxel)` and `ItemRegistry::voxel_for::<V>(item)`.
  `ItemDefinition` stays generic over `I` only and keeps the voxel byte.
- `PlacementInputPlugin<V>` becomes `PlacementInputPlugin<V, I>`, like
  `MiningInputPlugin<V, I>`. On a right press it places the voxel of the
  item in the selected hotbar slot of the `PrimaryContainer` and, when the
  placement succeeds, removes one unit from that slot. An empty slot, an
  item without a voxel, a missing registry or container, a cooldown, or a
  failed placement do nothing and consume nothing.
- The reach stays fixed at 6 world units: `CONTRACT.md` section 5 makes it
  common to every game, so #174's `PlacementConfig::reach` is dropped
  (owner's decision). The constant `INTERACTION_REACH` names it for the
  mining and placement adapters.
- `DefaultItem::item_definitions()` gives the block items of the terrain
  palette their `DefaultTerrainVoxel`.
- `minetest` starts with a stack of dirt in slot 1 (where the old mapping
  put dirt), so `mouse_input.json` keeps placing dirt.
- `minetest` seeded its starting inventory before its container existed
  (both in the same `Startup`, without order), so the inventory stayed
  empty; the two systems are chained. Placement from the inventory made the
  bug visible.

The right mouse button stays hardcoded; input ownership is #195.

Affected: `src/world/placement.rs`, `src/content/mod.rs`, `src/world/mod.rs`,
`src/prelude.rs`, `src/plugin_category.rs`, `src/world/raycast.rs`,
`src/world/mining.rs`, `src/ui/pause_menu.rs` (tests),
`examples/minetest.rs`, README, `docs/architecture.md`, CHANGELOG,
`CONTRACT.md`.

Consumer impact (breaking, 0.15.0):

- `PlacementInputPlugin::<V>::new()` becomes `PlacementInputPlugin::<V, I>::new()`
  and `placement_input_system::<V>` becomes `::<V, I>`.
- Placement with the adapter needs placeable items in the inventory.

## Migration

Register the item → voxel association of each placeable item and give the
player those items:

```rust
items.register(ItemDefinition::new("dirt", MyItem::Dirt).places(MyVoxel::Dirt))?;
```

Games on `DefaultItem` and `DefaultTerrainVoxel` register
`DefaultItem::item_definitions()`. A game that wants infinite placement
keeps calling `try_place_voxel` from its own system.

Rollback: revert the PR.
