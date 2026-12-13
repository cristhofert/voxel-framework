# Verify report — `place-held-item`

Date: 2026-12-13. Branch `claude/issue-179-placement`, on top of step 3
(`claude/issue-179-drops`, PR #205).

| Command | Result |
|---|---|
| `cargo fmt --check` | OK |
| `cargo clippy --all-features --all-targets -- -D warnings` | OK |
| `cargo clippy --no-default-features --all-targets -- -D warnings` | OK |
| `cargo doc --no-deps --all-features` | OK (one existing warning in `src/ui/hud.rs`) |
| `scripts/check-examples.sh` | OK |
| `cargo test --all-features --lib --tests` | 1078 + 21 passed (1 ignored, existing) |
| `cargo test --no-default-features --lib --tests` | 779 + 21 passed |
| `cargo test --doc --all-features items -- --test-threads=1` | 17 passed |
| `cargo test --doc --all-features content -- --test-threads=1` | 4 passed |
| `cargo test --doc --all-features placement -- --test-threads=1` | 4 passed |

The `minetest` chain fix came after this run; `scripts/check-examples.sh`
and the window run below cover it.

## Scenarios and tests

| Scenario | Test |
|---|---|
| Voxel placed by an item: Placeable and plain items | `content::tests::an_item_places_the_voxel_its_definition_names` (air too) |
| (built-in block items) | `content::tests::built_in_block_items_place_their_terrain_voxel` |
| Place the held item | `world::placement::held_item_tests::places_the_held_item_and_consumes_one` |
| The last unit empties the slot | `held_item_tests::the_last_unit_empties_the_slot` |
| Nothing to place | `held_item_tests::an_empty_slot_or_a_plain_item_places_nothing`, `without_an_item_registry_nothing_is_placed` |
| Cooldown | `held_item_tests::nothing_is_placed_or_consumed_during_the_cooldown` |
| Reach | `held_item_tests::a_wall_beyond_the_reach_gets_nothing` |

The tests run the real `placement_input_system` in a headless app. They
were written first and did not compile (12 errors: missing `places`,
`voxel_for`, the snapshot field and the second type parameter). The
pause-menu input tests now give the player dirt in the slot they select.

## Looked at in a window

`minetest --features automation` with `examples/automation/mouse_input.json`,
fresh world: exit 0, `ok: true`. After the scroll to slot 1 (dirt), the right
tap placed dirt at (8, 15, 8), the result the script had before the change;
the screenshot shows the dirt block in the pit. Before the chain fix the
same run placed nothing, because the starting inventory was empty.

## Not checked

- The hotbar draws no icon for the seeded items in `minetest`; whether it
  should is outside this change.
- The count going down in a window (covered by the tests).
