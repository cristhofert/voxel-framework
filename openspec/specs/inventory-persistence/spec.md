# Inventory Persistence Specification
## Purpose
Inventory JSON integrity only.

Source of truth: this file. Last updated by archive of `fixed-hotbar-layout` on 2026-12-14.

## Requirements
### Requirement: Save replacement (P1)
Signatures/schema MUST remain unchanged. Invalid source or serialized-DTO totals that overflow after item-byte decoding MUST yield InvalidInput before filesystem changes; runtime equality and the JSON schema remain unchanged. Save MUST preserve old bytes on pre-replace failure, clean temps, and atomically expose whole JSON; never delete-old-first/direct-write fallback. Existing Permissions/link MUST survive symlink-following replacement. Dangling/nonregular/readonly targets and Unix nlink>1 MUST be rejected; new files MUST be private. On Windows, private creation MUST install a protected DACL granting only the effective TokenUser SID via CREATE_NEW; persistent ACL support and handle-based single-user/noninherited/full-control DACL readback MUST pass before JSON data, otherwise fail closed. Native calls MAY use isolated documented unsafe with RAII; optional target-Windows windows-sys =0.61.2 (six required Win32 features) is activated by items. Power-cut durability and ownership/ACL/xattrs SHALL NOT be guaranteed.

#### Scenario: Failures and concurrent writers
- GIVEN an existing save
- WHEN partial-write/sync/replace fails or writers finish
- THEN failure MUST preserve old bytes/clean temps; success MUST leave one whole snapshot.

### Requirement: Layout-preserving load (P2)
Load MUST reject capacity!=slots.len() and per-item aggregate overflow as InvalidData. Zero/unknown/default/is_empty MUST become None at unchanged indexes; valid duplicates MUST survive. No broad migration/arbitrary capacity limit SHALL be introduced.

#### Scenario: Sparse and malformed saves
- GIVEN holes, duplicates, zero/unknown entries, or shape/aggregate errors
- WHEN loading
- THEN valid layout MUST survive normalization; shape/aggregate errors MUST fail.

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
