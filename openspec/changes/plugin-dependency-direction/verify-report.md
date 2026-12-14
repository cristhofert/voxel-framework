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
| `cargo clippy --all-targets -- -D warnings` with `--all-features`, `--no-default-features`, and `--no-default-features --features items` | ok (the first run flagged a `for` over a single element in a player test; fixed) |

## Looked at

`cargo run --example basic_world --features automation -- --automation <script>`
with a script that opens the menu, enters Settings, goes Back, then Resume,
waiting for `ui_visible` / `ui_hidden` at each step. The report says `ok: true`
for all 20 steps, so the menu screens appear and go away on the sub-state
transitions (`Main` → `Settings` → `Main` → no sub-state).

- `pause-menu.png`: "PAUSED" title and Resume / Settings / Quit, centered over
  the dimmed asteroid; no crosshair; hotbar at the bottom.
- `settings-menu.png`: "SETTINGS" with Field of View 90°, SFX Volume 100%,
  Render Distance 10 chunks, Sensitivity 100% and the arrow buttons, then
  "< Back". The pause buttons are gone; nothing overlaps.
- `resumed.png`: no menu; the crosshair is back at the center over the
  asteroid, so `PauseState::Playing` reached the crosshair.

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

- No "before" screenshots from a baseline worktree: the change is not meant to alter what is drawn, so only the "after" run was checked.
- Motion (the player at rest while paused) is covered by headless tests only.
- MSRV 1.89 lane not run locally.
