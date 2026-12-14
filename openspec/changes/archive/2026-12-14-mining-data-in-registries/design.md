# Design

## Definitions

```rust
BlockDefinition::new("stone", V::Stone).hardness(3.0).mining_level(1)
definition.hardness_value(); definition.mining_level_value();
ItemDefinition::new("iron_pickaxe", I::IronPickaxe).tool(2, 4.0)
definition.tool_level(); definition.tool_speed();
```

The getter names follow `EffectDefinition::max_stacks_value`, the existing
pattern where the builder already takes the plain name. Hardness is clamped
to `>= 0.0` and must be finite (non-finite becomes the default), so the break
time stays well defined. Snapshots gain `hardness`, `mining_level`,
`tool_level`, `tool_speed`.

## Lookups

`BlockRegistry::hardness_of(voxel) -> f32`, `mining_level_of(voxel) -> u8`,
`ItemRegistry::tool_of(item) -> (u8, f32)` go through the existing
voxel/item index (`get_by_voxel`, `get_by_item`). Constants
`DEFAULT_HARDNESS = 1.0`, `DEFAULT_MINING_LEVEL = 0` document the fallback.

## Readers

- `tick_mining(.., blocks: &BlockRegistry<V>, ..)`: the argument comes right
  after `chunks`.
- Systems take `Option<Res<BlockRegistry<V>>>` / `Option<Res<ItemRegistry<I>>>`
  and fall back to `BlockRegistry::default()` (an empty `HashMap` does not
  allocate). `hotbar_to_tool_system` stays generic over `I` only.
- The crosshair adapter's pure function gains the registry argument.
- The manifest fills `hardness` / `mining_level` / `tool_level` /
  `tool_speed` from the registries; the file format does not change.

## Built-in palettes

`block_definitions()` / `item_definitions()` are inherent functions on the
shipped enums, in `content`, returning the numbers the trait methods return
today, with ids from the voxel names in snake case. Nothing registers them
automatically: the framework stays neutral (#177), and a game opts in with
one loop. `content` already depends on `voxel` and, with `items`, on
`items`, so no new module dependency.
