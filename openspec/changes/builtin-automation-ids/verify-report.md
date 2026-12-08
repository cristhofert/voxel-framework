# Verify report

Date: 2026-12-08. Branch `claude/issue-128-automation-ids-builtin-ui`.

## Commands

Run one at a time on the shared target directory, after touching this
worktree's sources so another worktree's build of the same version was not
reused (the run counts below confirm it).

| Command | Result |
|---|---|
| `cargo fmt --check` | ok |
| `cargo check --all-targets` | ok, no warnings |
| `cargo check --no-default-features` | ok, no warnings |
| `cargo test --lib --tests` | 997 lib tests passed; integration 21 passed, 1 ignored |
| `cargo test --doc automation -- --test-threads=1` | 1 passed |

Left to GitHub CI: `--all-features`, the full doctest run, `--examples`, the
MSRV lane and packaging.

## Scenarios

| Scenario | Test |
|---|---|
| Pause menu | `ui::pause_menu::tests::the_pause_menu_names_its_overlay_and_buttons` |
| Settings rows | `ui::pause_menu::tests::the_settings_menu_names_every_arrow_and_value`, `the_arrow_ids_press_the_matching_setting` |
| Hotbar | `ui::hotbar::tests::the_hotbar_names_its_root_and_slots`, `ui::hotbar::content::tests::the_hotbar_content_names_the_selected_item_and_each_slot_text` |
| Loading screen | `ui::loading_screen_tests::the_loading_screen_names_its_parts` |

The tests were written before the code, but the code was also written before
they were first run, so their failure was checked afterwards by mutation:
with the id removed from `spawn_btn`, the loading overlay, the hotbar slots and
the slot symbols, all six failed with "… must be on exactly one entity"; with
the ids back, all six passed.

## Looked at

`basic_world --features automation` in a window, twice:

- A script that targets only ids (not shipped): waits for `loading.screen`
  visible and then hidden, for `hotbar.slot.0`, opens `pause.menu`, presses
  `pause.settings`, `settings.fov.increase` and
  `settings.render_distance.decrease`, goes back with `settings.back` and
  resumes with `pause.resume`. 25 of 25 steps succeeded. `ui_list` showed
  `settings.fov.value` going from `90°` to `95°` and
  `settings.render_distance.value` from `10 chunks` to `8 chunks`; the loading
  list held `loading.screen`, `loading.status`, `loading.bar` and
  `loading.bar.fill` (this example sets no heading).
- `examples/automation/pause_menu.json`, now with ids: 14 of 14 steps.

The screenshots of the pause menu and the settings screen look as before:
same layout, labels and alignment. No "before" screenshot was taken from a
baseline worktree, because the change adds no drawn element and touches no
style. That nothing else changed is covered by the existing layout, theme
and outline tests of the same screens, which still pass.

## Not checked

- The hotbar item content ids in a window: `basic_world` does not add the
  item content, so `hotbar.selected_name` and the symbol and count ids are
  covered by the unit test only.
- `loading.heading` in a window (no example sets a heading); unit test only.
- Options registered by a game in a window; unit test only (`chamfer`,
  `scale`).
