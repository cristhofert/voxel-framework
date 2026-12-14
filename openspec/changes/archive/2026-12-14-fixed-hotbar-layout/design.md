# Design

## Types

```rust
pub const HOTBAR_SLOTS: usize = 9;

#[derive(Resource)] pub struct HotbarLayout { hotbar_slots: usize }   // Default = 9
#[derive(Resource)] pub struct HotbarState  { selected: usize, slots: usize }
#[derive(Resource)] pub struct Inventory<I>  { slots: Vec<Option<InventorySlot<I>>> }
#[derive(Component)] pub struct PlayerInventory<I> {
    hotbar: Inventory<I>,
    equipment: Option<InventorySlot<I>>,
}
#[non_exhaustive] pub enum InventorySlotError { OutOfRange, InvalidStack }
```

- `HotbarLayout` has no public constructor besides `Default`; only
  `HotbarLayoutPlugin::new(slots)` builds another size. That is what makes
  "another layout only through a named plugin" hold in the type system:
  `HotbarState::with_slots` and `PlayerInventory::with_hotbar_slots` are
  `pub(crate)`, and the public entry is `PlayerInventory::with_layout(&HotbarLayout)`.
- `Inventory` drops the `capacity` field: the capacity is `slots.len()`, so
  the mismatch the old `validate_integrity` checked cannot be built.
  `validate_integrity` stays for zero/sentinel/overflow, which `set_slot`
  already rejects, as a defensive check before atomic exchange and save.
- `PlayerInventory` exposes `hotbar() -> &Inventory<I>` for reading but no
  `&mut Inventory`, because a `&mut` would let a caller replace the inventory
  with one of another size (`*inv = Inventory::new(14)`). The mutating
  methods are delegated (`add`, `remove`, `set_hotbar_slot`,
  `take_hotbar_slot`, `remove_from_hotbar_slot`).
- `PlayerInventory` implements `Container<I>` over the hotbar, so crafting
  and other `Container` code work unchanged. The equipment slot is outside
  `Container`: pickup and crafting never touch it.
- `ContainerComponent<I>(pub Inventory<I>)` stays a general container. Its
  public `.0` is safe now that `Inventory` guards its own invariants.

## Why a new component instead of `ContainerComponent` + `PrimaryContainer`

The pair let any capacity be the player inventory and kept "hotbar slot *i*
is container slot *i*" a convention. A dedicated type carries the layout and
the equipment slot and names the player inventory in queries.
`PrimaryContainer` would only duplicate it, so it is removed; a container of
the game's own is a `ContainerComponent<I>` as the owner's decision says.

## Layout plugin and system order

`HotbarLayoutPlugin` (Gameplay) inserts `HotbarLayout` and
`HotbarState::with_slots(n)` with `insert_resource`. `HotbarPlugin` uses
`init_resource`, which keeps an existing resource, so the result is the same
in either order. `HotbarUiPlugin` reads `slot_count()` at `Startup`, as it
read `slots` before. No schedule changes.

## Systems

Every `Query<&(mut) ContainerComponent<I>, With<PrimaryContainer>>` becomes
`Query<&(mut) PlayerInventory<I>>`: pickup (`drops.rs`), `hotbar_to_tool_system`,
`placement_input_system` (consumes with `remove_from_hotbar_slot(selected, 1)`),
crafting, `drop_inventory_on_death` (takes every hotbar slot and the equipment),
`publish_content` and `pulse_picked_slots`. `single()` semantics are kept.

## Persistence

The atomic writer becomes generic over the serialized DTO; `save_inventory`
keeps `InventoryDto` (`capacity`, `slots`) byte for byte.
`save_player_inventory` writes `PlayerInventoryDto { format: 2, hotbar,
equipment }`. `load_player_inventory` parses into an untagged enum of the two
DTOs (the old one has `capacity`, the new one `format`), decodes stacks with
the existing rules, then places them: index < layout size keeps its index,
the rest goes through `add`, and what `add` returns becomes
`LoadedPlayerInventory::overflow`. Equipment of the new format is restored;
of the old format it is empty. Unknown `format` values are rejected.

## Generics

No new trait. `PlayerInventory<I>` and `HotbarLayoutPlugin` follow the
existing pattern (`new()` + `Default`).
