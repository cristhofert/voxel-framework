# Verify report: `audio-ui-features`

Run on 2026-12-16 in the worktree of the change, with the shared target
directory, after touching every source file.

## Commands

| Command | Result |
|---|---|
| `cargo check --lib` with no default features; `items`; `items,crafting,mobs`; `audio`; `ui`; default; all features | all 7 pass, no warnings |
| `cargo fmt --check` | pass |
| `cargo clippy --all-features --all-targets -- -D warnings` | pass |
| `cargo clippy --no-default-features --all-targets -- -D warnings` | pass |
| `scripts/check-examples.sh` (each example with exactly its `required-features`) | pass |
| `cargo test --all-features --lib --tests` | lib 1,215; `doc_snippet_sync` 2; `headless` 5; `integration_tests` 21 (+1 ignored); `module_cycles` 4; `prelude_surface` 3 — all pass |
| `cargo test --lib --tests` (default features) | pass |
| `cargo test --no-default-features --lib --tests` | lib 660; `doc_snippet_sync` 2; `headless` 5; `integration_tests` 18 (+1 ignored); `module_cycles` 4; `prelude_surface` 3 — all pass |
| `cargo test --all-features --doc -- --test-threads=1` | 201 passed, 3 ignored |
| `cargo test --no-default-features --doc -- --test-threads=1` | 128 passed, 3 ignored |
| `RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --all-features` | pass, after one fix (below) |

The library test counts match the audit (1,207 all features at 0.15.0, 1,215
on `dev` before this change). Without default features the library runs 660
tests instead of 853: the 193 tests of the `ui` module and of the playback
layer are compiled only with their features.

## Scenarios

| Scenario | Evidence |
|---|---|
| Audio — Requests without playback | `audio::tests::sfx_plugin_turns_world_messages_into_requests_on_its_own` (only `SfxPlugin`, writes `VoxelPlaced`, asserts one `BlockPlace` request) passes in the no-default lane, where `audio` is off. |
| Audio — No audio backend in the dependency graph | `cargo tree -e normal --no-default-features --prefix none` lists none of `bevy_audio`, `rodio`, `cpal`, `alsa`, `alsa-sys`, `lewton`. With default features `bevy_audio`, `rodio`, `cpal` and `alsa-sys` are present. |
| UI — Bundle without the UI | `headless_plugins_and_voxel_plugin_run_without_ui_and_audio` (`tests/headless.rs`) ran and passed in the no-default lane: `VoxelPlugin` + `PausePlugin` update, `SfxConfig` exists. The `items` branch of its assertion (`HotbarState`) is compiled only in a lane with `items` and without `ui`, which CI does not run; the `cargo check --lib --features items` combination above compiles that configuration of the library, not the test. |
| UI — No UI stack in the dependency graph | Same `cargo tree`: none of `bevy_ui`, `bevy_text`, `taffy`, `cosmic-text`, `fontdb`, `swash`, `ttf-parser`, `bevy_sprite`. Present with default features. |
| Headless — Headless app without UI and audio | Same test: `HeadlessPlugins::without_generation()` builds and updates, `Assets<Mesh>` exists. |

## Measurements

Cold `CARGO_INCREMENTAL=0 cargo check --lib --no-default-features` in an
empty target directory, same machine (6 jobs):

| | Before (`dev` at `bc446bf`) | After |
|---|---|---|
| Wall time | 197.7 s | 102.5 s |
| Crates in the normal dependency graph (`cargo tree --no-default-features`, unique lines) | 342 | 282 |

With default features the graph has 344 lines after the change; the
default-feature graph before the change was not counted. The default feature
set enables the same Bevy features as before, so a game with default
features compiles the same dependencies.

A warm re-check of the crate alone is about 4 s in both cases; the gain is
in the dependencies a fresh build (CI, a server image) compiles.

## Decisions taken during apply

- `SfxFilter` stays available without `audio` (plain data a game may write
  from gameplay code); only its effect needs `DefaultAudioPlugin`. The
  proposal, design and audio delta were updated before implementing it.
- `bevy_sprite` moved to `ui`: every combination without `ui` compiles
  without it.
- Four doctests outside the gated modules (`audio` module example,
  `SfxFilter`, `SettingsPlugin`, `settings::custom`) use `DefaultAudioPlugin`
  or `PauseMenuPlugin`; they keep their visible text and get hidden
  `# #[cfg(feature = …)]` lines with an empty `main` otherwise.
- `keyboard_input_reaches_the_pause_menu` (`tests/headless.rs`) needs the
  pause menu, so it is gated on `ui`.

## Found by CI

`cargo doc` was left out of the first local run. The "Docs and package
audit" job of the pull request failed on a link the move to
`src/crafting/ui.rs` broke (`[CraftingPlugin<I>]`, no longer in scope
there). The link now points to `super::CraftingPlugin`, and the command
above passes locally.

## Not checked

- No example was run on screen: no drawing code changed, only where it is
  compiled. The examples were type-checked with their features.
- `cargo test --doc` with the default feature set was not run separately;
  the all-features and no-default runs bracket it.
- The MSRV lane (Rust 1.89.0) was not run locally; no new language feature
  is used.
- A game outside the repository built with `default-features = false` was
  not tried; the migration note in `CHANGELOG.md` is based on the compiler
  errors the no-default lanes showed.
