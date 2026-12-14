# Design

## Data

`ItemDefinition<I>` gains `places: Option<u8>`, the byte of the voxel.
`places<V: VoxelType>(voxel)` stores `voxel.to_byte()`, or `None` for
`V::air()`. `placed_voxel::<V>()` returns `V::from_byte(byte)`;
`ItemRegistry::voxel_for::<V>(item)` reads it through `get_by_item`. The
snapshot gains `places_voxel_byte: Option<u8>`. Keeping the byte avoids a
second type parameter on `ItemDefinition`, `ItemRegistry`,
`ItemContentPlugin` and every caller; the caller picks `V` at lookup, the
same way `VoxelBroken` carries a byte.

## Adapter

`placement_input_system::<V, I>` adds
`Query<&mut ContainerComponent<I>, With<PrimaryContainer>>` and
`Option<Res<ItemRegistry<I>>>`. Order: tick the cooldown; return unless the
right button was just pressed; read the selected slot, return when empty or
when `voxel_for` is `None`; raycast up to `INTERACTION_REACH` (a public constant in `world::raycast`
that mining uses too); call `try_place_voxel`; on `true`, decrement that slot (and clear it at zero).
The slot is decremented directly, not through `Container::remove`, so the
unit comes from the slot that was used even when another slot holds the
same item.

## Built-in data

`DefaultItem::item_definitions()` adds `.places(DefaultTerrainVoxel::X)` to
dirt, sand, wood, gravel, snow, coal_ore, iron_ore, cobblestone, sandstone,
planks and brick.
