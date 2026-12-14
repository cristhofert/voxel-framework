# Inventory persistence — delta for `fixed-hotbar-layout`

Adds requirements for saving and loading a `PlayerInventory`. The existing
requirements, which cover `save_inventory` / `load_inventory` of a general
`Inventory`, are unchanged.

### Requirement: Player inventory format
`save_player_inventory(&inventory, path)` MUST write a JSON object with
`"format": 2`, a `hotbar` array of one entry per hotbar slot and an
`equipment` entry, each `null` or `{ "item_byte", "count" }`, with the same
atomic replacement as `save_inventory`.

#### Scenario: Round trip
- GIVEN a player inventory with stacks in hotbar slots 0 and 4 and in the equipment slot
- WHEN it is saved and loaded with the same layout
- THEN the loaded inventory MUST hold the same stacks at the same places and the overflow MUST be empty

### Requirement: Player inventory load
`load_player_inventory(path, &layout)` MUST return a player inventory with
`layout.hotbar_slots()` hotbar slots and the stacks that did not fit.
It MUST read both the new format and the `save_inventory` format (whose
equipment is empty). A stored hotbar stack at an index below the layout
size MUST stay at that index; any other stack MUST be added to the hotbar
(topping up stacks of the same item, then free slots), and what is left
MUST be returned as overflow. No item MUST be lost. Invalid stacks MUST
follow the rules of `load_inventory`.

#### Scenario: Old 36-slot file
- GIVEN a file written by `save_inventory` from a 36-slot inventory with stacks in slots 0, 1 and 20 and a free slot 5
- WHEN it is loaded with the default layout
- THEN slots 0 and 1 MUST keep their stacks, the stack of slot 20 MUST be in the hotbar and the overflow MUST be empty

#### Scenario: Stacks that do not fit
- GIVEN an old file whose 12 slots hold 12 distinct items
- WHEN it is loaded with the default layout
- THEN the hotbar MUST hold the first 9 and the overflow MUST hold the other 3
