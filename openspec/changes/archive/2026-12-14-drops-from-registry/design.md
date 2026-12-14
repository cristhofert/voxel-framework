# Design

## Plugin

`DropsPlugin<V: VoxelType, I: ItemType>` (V first, like
`MiningInputPlugin<V, I>`). It initializes `MagnetConfig`, an empty
`BlockDropRegistry<I>` (`init_resource` keeps one the game inserted or that
`BlockDropContentPlugin` created), the `ItemPickedUp<I>` message, and the
systems. `spawn_drops_system::<V, I>` reads `Option<Res<BlockRegistry<V>>>`
(missing: nothing drops) and `Res<BlockDropRegistry<I>>`. The magnet,
lifetime and `spawn_dropped_item` parts stay generic over `I` only, so
`DeathDropsPlugin<I>` and game-made drops do not change.

## Roll

`BlockDropRegistry::drops_for_voxel(voxel, blocks, seed) -> Vec<(I, u32)>`
iterates `get_for_voxel` in registration order and rolls each definition
with the existing LCG (`salt` = index), so results are those of the old
`DropTable::get_drops` for the same entries and seed. The LCG helpers move
from `items::drops` to `content` as private functions; `drops.rs` keeps the
world-position seed.

## Built-in drops

`DefaultItem::terrain_block_drops() -> Vec<(ContentId, BlockDropDefinition<DefaultItem>)>`
lists exactly what the byte identity produced for `DefaultTerrainVoxel`:
dirt, sand, wood, gravel, snow, coal_ore, iron_ore, cobblestone, sandstone,
planks, brick, each dropping one item of the same kind. Grass, stone,
leaves and water had no identity item and stay without drops. A game
registers them with a loop; `minetest` then replaces grass, stone, wood,
snow and coal_ore with its own rules.

## Manifest

`drop_overrides` is built from `BlockDropRegistry` × `BlockRegistry`: one
entry per drop of a registered block, `voxel_byte` from the block's voxel.
Drops of an unregistered block id are skipped (`validate_blocks` reports
them). The format does not change.
