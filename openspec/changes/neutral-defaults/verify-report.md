# Verify report — neutral defaults

Branch `claude/issue-177-neutral-defaults`, from `origin/dev` 00c7896.

## Commands

| Command | Result |
|---|---|
| New tests before the implementation (`the_default_player_walks_on_the_ground`, `the_default_sky_is_a_plain_color`, `a_world_toml_without_a_sky_section_gives_a_plain_sky`, `the_bytes_of_the_removed_asteroid_items_decode_to_empty`) | 4 failed, as expected |
| `cargo fmt --check` | clean |
| `cargo clippy --all-features --all-targets -- -D warnings` | clean |
| `cargo clippy --no-default-features --all-targets -- -D warnings` | clean |
| `cargo check --all-features --all-targets` | clean |
| `cargo test --all-features --lib --tests` | 1079 lib + 21 integration passed (1 ignored timing probe) |
| `cargo test --no-default-features --lib --tests` | 750 lib + 18 integration passed (1 ignored) |
| `cargo test --all-features --doc -- --test-threads=1` | 185 passed, 3 ignored |
| `cargo doc --no-deps --all-features` | builds; one warning in `src/ui/hud.rs` (redundant link target), present before this change, not touched |
| `scripts/check-examples.sh` | every example checks with exactly its `required-features` |

## Scenarios

| Scenario | Test |
|---|---|
| Neutral palette byte mapping | `voxel::tests::the_default_palette_is_the_neutral_block_palette` |
| Old palette bytes (`asteroid`) | `generator::asteroid::tests::the_asteroid_palette_keeps_the_old_bytes`; mining data in `asteroid_block_definitions_keep_their_mining_data` |
| Same asteroid chunks as before | existing `generator::asteroid::material_tests` (frozen legacy generator) and the asteroid integration tests, run with `--all-features` |
| `[asteroids]` section present / absent | `the_asteroids_section_is_read_by_the_generator_config`, `a_document_without_an_asteroids_section_gives_the_defaults` |
| Old `world.toml` with `[asteroids]` still parses | `world::config::tests::test_from_str_parses_correctly` |
| Grounded default | `player::tests::the_default_player_walks_on_the_ground`, `player_config_default_values`, `player_mode_defaults_to_grounded`; free flight unchanged when chosen: the existing free-flight movement and roll tests |
| Plain default sky, no sky entities | `skybox::tests::the_default_sky_is_a_plain_color`, `the_default_sky_spawns_nothing_and_paints_the_background` |
| `world.toml` without `[skybox]` | `world::config::tests::a_world_toml_without_a_sky_section_gives_a_plain_sky` |
| Removed item bytes → `Empty` | `items::inventory::tests::the_bytes_of_the_removed_asteroid_items_decode_to_empty` |

## Looked at

With the `automation` feature, on this machine (display :0):

- `survival_terrain` (no `SkyboxConfig` of its own, so the new default), camera
  teleported to the spawn and turned to the horizon: the sky above the sand
  terrain is a flat light blue, with no stars or other sky geometry. Crosshair,
  "Looking at" label and hotbar draw as before.
- `basic_world --features asteroid,automation`, camera turned up: black
  background with the scattered white stars of the starfield, which the
  example now asks for explicitly, and an asteroid with its textures in the
  corner.

## Not checked

- No "before" screenshots: the shared `baseline` worktree is in use by
  another session and writes to the same `automation/` directory. The old
  default (starfield) is what `basic_world` shows above.
- `visual_check` screenshots were not taken; it compiles, and it now inserts
  the starfield explicitly unless `--static-sky`, so its pictures should not
  change.
- In both runs the hotbar of `survival_terrain` showed empty slots; not investigated
  (the example's starting items are seeded by its own setup system, which
  this change only touched for item names).
- Loading a world saved before this change with `AsteroidVoxel` was not
  tried by hand; the bytes are covered by the unit tests above.
