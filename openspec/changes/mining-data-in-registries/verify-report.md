# Verify report — `mining-data-in-registries`

Date: 2026-12-13. Branch `claude/issue-179-mining-data`, on top of step 1
(`claude/issue-179-registries`, PR #203).

| Command | Result |
|---|---|
| `cargo fmt --check` | OK |
| `cargo clippy --all-features --all-targets -- -D warnings` | OK |
| `cargo clippy --no-default-features --all-targets -- -D warnings` | OK |
| `scripts/check-examples.sh` | OK |
| `cargo test --all-features --lib --tests` | 1072 + 21 passed (1 ignored, existing) |
| `cargo test --no-default-features --lib --tests` | 779 + 21 passed |
| `cargo test --doc --all-features mining -- --test-threads=1` | 7 passed |
| `cargo test --doc --all-features content -- --test-threads=1` | 3 passed |

## Scenarios and tests

| Scenario | Test |
|---|---|
| Mining data of a block: Defined and undefined voxels | `content::tests::block_mining_data_has_defaults_and_is_looked_up_by_voxel` (plus `hardness_is_never_negative_or_not_finite`) |
| Tool data of an item: Tool and bare hand | `content::tests::item_tool_data_has_defaults_and_is_looked_up_by_item` |
| Mining reads the registries: Hard block, weak tool / right tool | `world::mining::tests::mining_reads_hardness_and_level_from_the_block_registry`; crosshair: `ui::crosshair::tests::voxel_needs_a_tool_level_that_can_mine_it` |
| Mining reads the registries: No registries | `world::mining::tests::without_a_block_registry_every_solid_voxel_breaks_in_break_time` |
| (held tool from the item registry) | `world::mining::tests::the_held_tool_comes_from_the_item_registry` |
| (built-in definitions keep today's numbers) | `content::tests::built_in_block_definitions_keep_the_palette_numbers`, `built_in_item_definitions_keep_the_tool_numbers` |
| (manifest from the registries) | `world::manifest::tests::palette_mining_data_comes_from_the_registries` |

The tests were written first and did not compile (31 errors: missing
builders, getters, lookups and constants). The existing tests that relied on
`mining_level` overrides of test voxels now register block definitions.

## Looked at in a window

`minetest --features automation` with `examples/automation/mouse_input.json`
from a fresh world: exit 0, `ok: true`. The block label reads "Sand
(hardness: 0.5, lvl: 0)", now from the registered definitions; holding the
left button dug from y = 17 to y = 14 and the right tap placed dirt, as
before the change.

## Not checked

- Stone needing a tool in a window (covered by the mining test).
- The 2×2 patch breaks neighbors with hardness `0.0` (water) if their level
  allows it; that was already so with the trait methods and is #173's to
  change.
