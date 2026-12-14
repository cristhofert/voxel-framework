# Verify report — `emit-defined-sounds`

Date: 2026-12-13. Branch `claude/issue-202-sound-events`, on `origin/dev` 00c7896.

| Command | Result |
|---|---|
| `cargo fmt --check` | OK |
| `cargo clippy --all-features --all-targets -- -D warnings` | OK |
| `cargo clippy --no-default-features --all-targets -- -D warnings` | OK |
| `cargo doc --no-deps --all-features` | OK (one existing warning in `src/ui/hud.rs`) |
| `cargo test --all-features` | 1079 lib + 21 + 185 doc passed |
| `cargo test --no-default-features` | 776 lib + 21 + 149 doc passed |
| `cargo test --doc audio -- --test-threads=1` | 5 passed |
| `cargo test --doc drops -- --test-threads=1` | 8 passed |

No example source changed (only `examples/basic_world.md`), so
`scripts/check-examples.sh` was not run.

## Scenarios and tests

| Scenario | Test |
|---|---|
| Start of mining | `audio::tests::first_mining_progress_requests_the_mining_sound_at_the_voxel` |
| Repeats at the interval | `audio::tests::mining_sound_repeats_at_the_interval` |
| Break frame | `audio::tests::break_frame_requests_no_mining_sound` |
| New voxel | `audio::tests::another_voxel_or_a_restart_requests_the_mining_sound_at_once` |
| Invalid interval | `audio::tests::invalid_mining_interval_keeps_only_the_first_request` |
| (default interval) | `audio::tests::mining_interval_defaults_to_a_quarter_second` |
| Slot change | `audio::tests::hotbar_selection_change_requests_the_hotbar_sound` (`items`) |
| Drop collected | `items::drops::tests::collecting_a_drop_requests_the_pickup_sound_at_the_drop` |
| Full container | `items::drops::tests::a_full_container_requests_no_pickup_sound` |

The tests were written first, against a scaffold with only the new
`SfxConfig` field: seven failed (no request written; the hotbar test
panicked on the unregistered message). The default-interval and
full-container tests passed against the scaffold, as expected.

## Not checked

Nothing is drawn, so there is no screenshot. The sounds were not listened
to: the tests read the `SfxRequest` messages, not the audio output.
