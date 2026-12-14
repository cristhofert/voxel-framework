# Verify report — `drops-from-registry`

Date: 2026-12-13. Branch `claude/issue-179-drops`, on top of step 2
(`claude/issue-179-mining-data`, PR #204).

| Command | Result |
|---|---|
| `cargo fmt --check` | OK |
| `cargo clippy --all-features --all-targets -- -D warnings` | OK |
| `cargo clippy --no-default-features --all-targets -- -D warnings` | OK |
| `scripts/check-examples.sh` | OK |
| `cargo doc --no-deps --all-features` | OK (one existing warning in `src/ui/hud.rs`) |
| `cargo test --all-features --lib --tests` | 1070 + 21 passed (1 ignored, existing) |
| `cargo test --no-default-features --lib --tests` | 779 + 21 passed |
| `cargo test --doc --all-features items -- --test-threads=1` | 17 passed |
| `cargo test --doc --all-features content -- --test-threads=1` | 4 passed |

The 1070 are 1072 of step 2, minus the 8 `DropTable` unit tests and the 3
bridge tests of `content`, plus the 9 new tests below. The tests ran before
the branch was rebased on the step 2 fix of two rustdoc links; that fix
touches doc comments only, and `cargo doc` ran after it.

## Scenarios and tests

| Scenario | Test |
|---|---|
| Drops of a broken voxel: Registered drop | `items::drops::tests::the_plugin_keeps_a_drop_registry_the_game_filled`, plus the existing plugin tests, now on registry rules (`broken_voxel_spawns_one_mapped_drop_at_world_position`, lifetime and pickup tests) |
| Drops of a broken voxel: No definition, no drop | `items::drops::tests::a_broken_voxel_whose_block_has_no_drops_drops_nothing`, `without_a_block_registry_nothing_drops`; `content::tests::a_voxel_without_a_block_or_without_drops_drops_nothing` |
| Drops of a broken voxel: Several drops and chance | `content::tests::drops_for_voxel_rolls_the_drops_of_its_block_in_order`, `a_drop_of_chance_zero_never_drops` |
| Replacing the drops of a block: Override a built-in drop | `content::tests::replace_drops_makes_them_the_only_drops_of_the_block` |
| (built-in terrain drops equal the old identity) | `content::tests::built_in_terrain_drops_are_the_old_byte_identity`, over every byte |
| (manifest from the registries) | `world::manifest::tests::drop_overrides_come_from_the_block_drop_registry` |

The new tests were written first and did not compile (51 errors: missing
`drops_for_voxel`, `replace_drops`, `terrain_block_drops` and the second
type parameter of `DropsPlugin`).

## Looked at in a window

`minetest --features automation`, fresh world, a script that digs the sand
under the spawn for one second and then looks at the pit from the side
(`drops_check2.json`, kept out of the repository). Both this branch and
`origin/dev` (`3f7280a`, where sand dropped through the byte identity)
show the same frame: sand-colored drop cubes rising from the pit and five
"+1 Sand" pickup notifications.

## Not checked

- The drops `minetest` overrides (stone → cobblestone, wood → log, snow →
  snowballs, coal ore → coal) in a window: they are plain `replace_drops`
  calls, covered by the replace test.
