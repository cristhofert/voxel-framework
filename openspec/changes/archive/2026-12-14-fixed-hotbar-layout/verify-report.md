# Verify report — `fixed-hotbar-layout`

Date: 2026-12-13. Shared target dir; sources touched before every cargo run.

## Commands

| Command | Result |
|---|---|
| `cargo fmt --check` | ok |
| `cargo clippy --all-features --all-targets -- -D warnings` | ok |
| `cargo clippy --no-default-features --all-targets -- -D warnings` | ok |
| `cargo test --all-features --lib --tests` | 1086 lib + 21 integration passed (1 ignored, as before) |
| `cargo test --no-default-features --lib --tests` | 770 lib + 21 integration passed |
| `cargo doc --no-deps --all-features` | ok; one warning, pre-existing in `src/ui/hud.rs:1203` (not touched here) |
| `cargo test --all-features --doc {items,hotbar,mining,placement} -- --test-threads=1` | 21 + 5 + 7 + 4 passed |
| `scripts/check-examples.sh` | ok |

The new tests were written before the implementation. The first run that
reached them happened after the implementation, so the red step was not
observed for them; two of them then failed for a missing input resource in
the test app (fixed in the test, not in the code).

## Scenarios

| Scenario | Test |
|---|---|
| Default hotbar | `items::hotbar::tests::default_hotbar_has_nine_slots`, `hotbar_plugin_alone_gives_nine_slots` |
| Out-of-range selection | `select_clamps_to_the_last_slot`, `scroll_wraps_at_both_ends` |
| Larger hotbar through the plugin | `layout_plugin_sets_the_size_in_either_order`, `layout_hotbar_selects_its_last_slot`, `layout_of_zero_slots_panics` |
| Pickup never fills the equipment slot | `items::inventory::player_inventory_tests::pickup_never_fills_the_equipment_slot`, `count_and_remove_ignore_the_equipment_slot` |
| Swap with the equipment slot | `swap_trades_a_hotbar_stack_with_the_equipment` |
| Invalid stack rejected | `invalid_slot_writes_change_nothing`, `take_and_partial_removal_from_one_slot` |
| Death drops include the equipment | `items::death_drops::tests::the_equipment_is_dropped_with_the_hotbar`, `a_death_without_a_player_inventory_is_ignored` |
| Framework systems read the player inventory | existing drops, mining (`hotbar_to_tool_system`), placement (`held_item_tests`), crafting, pause-menu and hotbar content tests, ported to `PlayerInventory` |
| Round trip | `items::persistence::player_inventory_tests::player_inventory_round_trip_keeps_every_place` |
| Old 36-slot file | `an_old_36_slot_file_fills_the_hotbar_and_keeps_the_first_places` |
| Stacks that do not fit | `stacks_that_do_not_fit_are_returned_as_overflow`, `a_layout_change_moves_stacks_without_losing_any` |
| Invalid files | `unknown_format_and_invalid_stacks_are_rejected` |

## Looked at

- `cargo run --example hotbar_terrain --features automation -- --automation examples/automation/hotbar_terrain.json`:
  `report.json` ok. The screenshot shows one centered row of 9 slots at the
  bottom; slots 1–4 hold the four terrain colors with count "1", slots 5–9
  are empty and faded, slot 1 is selected (lighter) and "Rock Fragment" is
  written above the row. No overlap or clipping. Same layout as before the
  change; only the data source moved from `ContainerComponent` +
  `PrimaryContainer` to `PlayerInventory`.
- `cargo run --example hotbar_icons -- 800 600 --verify` (14 slots through
  `HotbarLayoutPlugin::new(14)`): `HOTBAR_LAYOUT_OK 800x600 slots=14`.

## Not checked

- No "before" screenshot from a baseline worktree: the drawing code did not
  change, only where it reads the inventory.
- `minetest`'s inventory overlay (now 9 + equipment) was compiled, not run.
- The equipment slot is not drawn by the framework, so there is nothing of it
  to look at.
- MSRV 1.89 lane not run locally (CI covers it).
