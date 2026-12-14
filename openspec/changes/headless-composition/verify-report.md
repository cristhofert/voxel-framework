# Verify report — headless-composition

Date: 2026-12-13. Branch `claude/issue-197-headless-tests` on `origin/dev` 00c7896.

## Commands

| Command | Result |
|---|---|
| `cargo fmt --check` | ok |
| `cargo clippy --all-features --all-targets -- -D warnings` | ok |
| `cargo clippy --no-default-features --all-targets -- -D warnings` | ok |
| `cargo doc --no-deps --all-features` | ok; one warning, pre-existing in `src/ui/hud.rs:1203` (a redundant link target in `headless.rs` was fixed) |
| `cargo test --all-features --lib --tests` | lib 1070, `headless` 5, `integration_tests` 21 (+1 ignored) passed |
| `cargo test --no-default-features --lib --tests` | lib 770, `headless` 5, `integration_tests` 21 (+1 ignored) passed |
| `cargo test --doc headless -- --test-threads=1` | 1 passed (`no_run`: compiled only, so the example's `PlayerPlugin` writes nothing to the working directory) |

The test counts differ between the two feature sets as expected, so neither
run reused another worktree's binary.

## TDD

`tests/headless.rs` was written first and failed to compile (`HeadlessPlugins`
did not exist). As a control, the same file with `MinimalPlugins` in place of
the group was run once: all five tests panic at `src/render/mod.rs:54`
(`embedded_asset!` needs the asset server), so the group is what makes the
composition run.

## Scenarios

| Scenario | Test (`tests/headless.rs`) |
|---|---|
| Full composition updates headless | `the_full_composition_runs_headless_and_generates_terrain` |
| Keyboard input goes through Bevy's input path | `keyboard_input_reaches_the_pause_menu` |
| Mouse messages are registered | `mouse_messages_are_registered` |
| No chunk is generated | `generation_can_be_turned_off` |
| Chunks the test inserts are kept | `chunks_inserted_by_the_test_stay_when_generation_is_off` |

The composition covers what the enabled features allow: with no default
features, the item, crafting and mob plugins are left out and the test still
passes.

## Not checked

- Nothing is drawn: no screenshot applies.
- Asset loads (fonts, sounds) never finish headless; only checked that the
  composition tolerates it for the plugins in the test, not for every plugin
  of the catalog (for example `CrosshairPlugin` variants, `SkyboxPlugin`
  modes other than the default, `AutomationPlugin`).
- A downstream game's own composition: out of this repository.
