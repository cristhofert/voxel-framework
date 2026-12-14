# Fixed 9-slot hotbar and one equipment slot

Closes #176 (audit finding C1). `CONTRACT.md` section 4 says the hotbar has
9 slots and there is one equipment slot, and that another layout comes only
from a named plugin. Today nothing enforces it: `HotbarState { pub selected,
pub slots }` and `HotbarState::new(n)` accept any size, the framework's own
docs use 14 slots, there is no equipment slot, `Inventory { pub slots, pub
capacity }` can break `capacity == slots.len()`, and hotbar slot *i* is
container slot *i* only by convention.

Scope (owner's decision of 2026-12-13): **9 + 1 only.** The player
inventory is the 9 hotbar slots and one equipment slot, with no built-in
storage. Extra storage is a container of the game's own
(`ContainerComponent<I>`, which stays a general container).

- `HOTBAR_SLOTS = 9`.
- `PlayerInventory<I>`: a component that owns the hotbar slots and the
  equipment slot, with private fields and accessors. It replaces the pair
  `ContainerComponent<I>` + `PrimaryContainer` as the player inventory, so
  the hotbar slot *i* is the inventory slot *i* by construction.
  `PrimaryContainer` is removed.
- `HotbarState`: private fields; `selected()` is always a valid slot;
  `new(n)` and `pub slots` are removed.
- `HotbarLayoutPlugin::new(slots)`: the dedicated, opt-in plugin for
  another hotbar size. It is the only way to build a `HotbarLayout` other
  than the default 9; `HotbarState` and `PlayerInventory::with_layout` follow
  it. It is in no bundle.
- `Inventory<I>`: private fields with accessors; a slot is written only
  through checked methods, so its invariants always hold.
- Persistence: `save_player_inventory` / `load_player_inventory` write and
  read a new format (hotbar + equipment). The reader also takes the file
  `save_inventory` wrote from a former primary container; stacks that do not
  fit in the hotbar are returned to the game, never dropped. `save_inventory`
  / `load_inventory` keep their format for general containers.
- The equipment slot is storage only: the framework does not interpret it,
  does not draw it, and pickup does not fill it. `DeathDropsPlugin` drops it
  with the hotbar.

Not in scope: built-in storage, an equipment UI, input rebinding (#181),
prelude trimming (#183).

Affected: `src/items/{inventory,hotbar,persistence,death_drops,drops,mod}.rs`,
`src/ui/hotbar.rs`, `src/ui/hotbar/content.rs`, `src/world/{mining,placement}.rs`,
`src/crafting/mod.rs`, `src/ui/pause_menu.rs` (tests), `src/prelude.rs`,
`src/plugin_category.rs`, examples using the inventory, README, `docs/hotbar.md`,
`docs/drops.md`, CHANGELOG, `CONTRACT.md`, `AGENTS.md`.

## Consumer impact (breaking, 0.15.0)

- Spawn `PlayerInventory::<I>::new()` instead of
  `(ContainerComponent::<I>::new(n), PrimaryContainer)`; query
  `&PlayerInventory<I>` instead of `(&ContainerComponent<I>, With<PrimaryContainer>)`.
- Hotbar size other than 9: add `HotbarLayoutPlugin::new(n)` and spawn
  `PlayerInventory::with_layout(&layout)`.
- A primary container larger than the hotbar: move the extra slots to a
  `ContainerComponent<I>` of the game's own.
- `hotbar.selected` → `hotbar.selected()`, `hotbar.slots` → `hotbar.slot_count()`;
  `inventory.slots` / `.capacity` → `slots()` / `capacity()`; writes go
  through `set_slot`, `take_slot`, `remove_from_slot`.
- Saved player inventories: `load_player_inventory` reads the old file; the
  first save writes the new format, which an older framework cannot read.

## Rollback

Revert the PR. A save written in the new format would then not be readable
by `load_inventory`; a game that rolls back must keep the old file or
convert it (the new format holds the same stacks, plus the equipment slot).
