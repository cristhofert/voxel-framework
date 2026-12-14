# Items — delta for `fixed-hotbar-layout`

Adds requirements for the fixed hotbar, the equipment slot and the player
inventory to the `items` capability. "Representational Integrity" is
modified: the capacity/length mismatch can no longer be built, because the
fields of `Inventory` are private. Other requirements are unchanged.

### Requirement: Fixed hotbar size
`HOTBAR_SLOTS` MUST be 9. `HotbarState::default()` MUST have 9 slots and
select slot 0. `HotbarState` MUST NOT expose a public constructor that takes
a size or a writable slot count. `selected()` MUST always be lower than
`slot_count()`: `select` clamps and `scroll` wraps.

#### Scenario: Default hotbar
- GIVEN an app with `HotbarPlugin` and no layout plugin
- WHEN the app starts
- THEN `HotbarState::slot_count()` MUST be 9 and `selected()` MUST be 0

#### Scenario: Out-of-range selection
- GIVEN a 9-slot hotbar
- WHEN `select(100)` is called
- THEN `selected()` MUST be 8

### Requirement: Dedicated layout plugin
`HotbarLayoutPlugin::new(slots)` MUST be the only public way to obtain a
`HotbarLayout` whose size is not `HOTBAR_SLOTS`. It MUST insert that layout
and a `HotbarState` of the same size whatever the order it is added in
relative to `HotbarPlugin`. A size of 0 MUST panic in `new`. No bundle MUST
add it.

#### Scenario: Larger hotbar through the plugin
- GIVEN an app with `HotbarPlugin` and `HotbarLayoutPlugin::new(14)`, in either order
- WHEN the app starts
- THEN `HotbarState::slot_count()` and `HotbarLayout::hotbar_slots()` MUST be 14

### Requirement: Player inventory
`PlayerInventory<I>` MUST be a component with private fields that holds
the hotbar slots and one equipment slot. `new()` and `default()` MUST give
`HOTBAR_SLOTS` empty hotbar slots and an empty equipment slot;
`with_layout(&layout)` MUST give `layout.hotbar_slots()` hotbar slots. Its
number of hotbar slots MUST NOT change after construction. Hotbar slot *i*
MUST be inventory hotbar slot *i*. `add`, `remove`, `count_of`, `is_full`
and the `Container<I>` implementation MUST work on the hotbar slots only;
the equipment slot MUST change only through the equipment methods.

#### Scenario: Pickup never fills the equipment slot
- GIVEN a player inventory whose 9 hotbar slots hold 9 distinct items and whose equipment slot is empty
- WHEN `add` is called with a new item
- THEN `add` MUST return the whole count and the equipment slot MUST stay empty

#### Scenario: Swap with the equipment slot
- GIVEN a player inventory with a stack in hotbar slot 2 and another in the equipment slot
- WHEN `swap_equipment_with_hotbar(2)` is called
- THEN the two stacks MUST have traded places and no item MUST be created or lost

### Requirement: Checked slot writes
`Inventory<I>` MUST keep its fields private. `set_slot`, the player
inventory's slot setters and `set_equipment` MUST reject an index out of
range, a zero count, a default or `is_empty` item, and a stack that would
take an item's total above `u32::MAX`, returning an error and changing
nothing. `remove_from_slot(index, n)` MUST take at most `n` from that slot
only and clear it at zero.

#### Scenario: Invalid stack rejected
- GIVEN an empty inventory of 9 slots
- WHEN `set_slot(3, Some(stack with count 0))` is called
- THEN it MUST return an error and slot 3 MUST stay empty

### Requirement: Framework systems read the player inventory
Pickup, tool stats, the placement adapter, crafting, death drops and the
hotbar content MUST read the unique `PlayerInventory<I>` entity; with none
or several they MUST do nothing, as before. Death drops MUST drop every
hotbar stack and the equipment stack.

#### Scenario: Death drops include the equipment
- GIVEN `DeathDropsPlugin<I>` and a player inventory with a stack in hotbar slot 0 and one in the equipment slot
- WHEN the player dies
- THEN two drops MUST be spawned and the player inventory MUST be empty
