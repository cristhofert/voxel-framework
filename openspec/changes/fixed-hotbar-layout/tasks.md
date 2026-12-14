# Tasks

## Scaffolding and tests first

- [x] 1. Failing tests: hotbar default/clamp/wrap through accessors; layout plugin in both orders; player inventory construction, pickup excludes equipment, swap, checked setters; persistence round trip, old 36-slot file, overflow.

## Core

- [x] 2. `Inventory` private fields and accessors, `InventorySlotError`, `remove_from_slot`.
- [x] 3. `HOTBAR_SLOTS`, `HotbarState` accessors, `HotbarLayout`, `HotbarLayoutPlugin`.
- [x] 4. `PlayerInventory<I>` with `Container<I>`; remove `PrimaryContainer`.
- [x] 5. `save_player_inventory`, `load_player_inventory`, `LoadedPlayerInventory`.

## Wiring

- [x] 6. Drops, tool stats, placement, crafting, death drops, hotbar UI and content read `PlayerInventory`.
- [x] 7. Prelude, plugin categories, existing tests.

## Examples and docs

- [x] 8. Examples (`minetest`, `drops`, `visual_check`, `hotbar_icons` via `HotbarLayoutPlugin::new(14)`, `hotbar_terrain`, others).
- [x] 9. README, `docs/hotbar.md`, `docs/drops.md`, AGENTS.md, CONTRACT.md, CHANGELOG.

## Verify

- [x] 10. fmt, both clippy lanes, `cargo doc`, examples, tests in both feature sets, doctests; hotbar screenshot with automation; `verify-report.md`.
