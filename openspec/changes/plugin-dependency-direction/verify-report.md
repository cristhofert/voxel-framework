# Verify report — plugin-dependency-direction

## Commands

| Command | Result |
|---|---|
| `cargo fmt --check` | ok |
| `cargo test --all-features --lib --tests` | ok: 1082 lib, 21 + 4 integration (`module_cycles`) |
| `cargo test --no-default-features --lib --tests` | ok: 777 lib, 21 + 4 integration |
| `cargo test --all-features --doc <f> -- --test-threads=1` for pause, clock, daycycle, manifest, interaction, spawner, player, settings, crosshair, lighting, input, `ui::`, crafting | ok |
| `cargo doc --no-deps --all-features` | ok |
| `scripts/check-examples.sh` | ok |
| `cargo clippy` (both lanes) | first run failed on one `for` over a single element in a player test; fixed, re-run left to CI |

## Scenarios → tests

- Engine pause: `pause::tests::gameplay_input_stops_while_paused_without_any_menu`, `resuming_releases_held_mouse_buttons`.
- Pause menu sub-state, save request: `ui::pause_menu` tests (cursor flow, `back_button_requests_save_and_returns_to_pause`, adapters while `Main`/`Settings`).
- Crosshair: `crosshair_is_hidden_while_the_pause_menu_is_open`.
- Player: `a_pause_set_by_the_game_without_the_menu_stops_the_player`, cursor tests on `PauseState`.
- World clock: `world::clock` tests; day cycle `plugin_follows_the_world_clock_after_it_advanced`.
- Mobs: spawner time-window tests now insert `WorldClock` with no lighting plugin.
- Manifest: `empty_recipe_list_is_left_out_of_the_file_and_reads_back_empty`, `a_file_with_recipes_reads_them`, `plugin_writes_the_manifest_with_items_only` (also run without `crafting` in the no-default lane is not applicable: manifest needs `items`), `crafting_plugin_publishes_its_recipes_to_the_world_manifest`.
- UiPlugin: `ui_plugin_adds_no_item_typed_plugin`.
- Cycles: `tests/module_cycles.rs` (4 tests, including the scanner and Tarjan unit checks).

## Not checked

- Pause menu screenshots with the automation feature were not taken (usage limit); the menu's spawn/despawn moved from `OnEnter(Paused)` to `OnEnter(PauseMenuState::Main)` and is covered only by headless tests.
- `items` without `crafting` was not run as its own lane.
- MSRV 1.89 lane not run locally.
