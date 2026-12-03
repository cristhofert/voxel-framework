# Verify report

Date: 2026-12-03.

## Checks run locally

- `cargo fmt --check`: clean.
- `cargo test --lib`: 874 passed.
- `cargo test --test integration_tests`: 21 passed, 1 ignored.
- `cargo test --doc settings -- --test-threads=1`: 2 passed.
- `cargo check --examples` and `cargo check --lib --no-default-features`: no warnings.

## Requirements against tests (`src/settings.rs`, `src/ui/pause_menu.rs`)

| Requirement | Test |
|---|---|
| Settings file of a world | `the_file_of_a_world_is_inside_its_world_directory` |
| Applied at startup | `a_saved_file_is_applied_at_startup`, `the_saved_field_of_view_reaches_the_spawned_camera` |
| Unusable file changes nothing | `a_missing_file_leaves_the_configuration_untouched`, `an_unreadable_file_leaves_the_configuration_untouched` |
| Limited to the menu ranges | `values_outside_the_menu_ranges_are_limited`, `values_that_are_not_numbers_are_skipped` |
| Configured unload distance is kept | `a_render_distance_equal_to_the_configured_one_keeps_the_unload_distance` |
| Written on request | `a_save_request_writes_the_current_values`, `what_is_saved_is_what_the_next_start_loads`, `the_plugin_runs_without_the_pause_menu_and_without_the_resources` |
| Menu writes the configured field of view | `fov_button_updates_the_camera_and_the_player_config` |

## Not verified

- The tests were written together with the code and passed on their first
  run; none of them was seen failing first.
- The order after the `world.toml` load is not covered by a test: the tests
  insert `WorldConfig` directly and do not add `WorldConfigPlugin`, which
  reads `world.toml` from the working directory.
- Nothing was checked in a window: the menu was not opened and no file was
  written by a running example.
- `cargo doc`, `--all-features` and the MSRV toolchain are left to CI.
