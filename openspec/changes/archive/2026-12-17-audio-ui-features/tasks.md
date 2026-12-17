# Tasks: `audio-ui-features`

## Scaffolding

1. [x] Add the `audio` and `ui` features to `Cargo.toml`, move the Bevy
   features and `ttf-parser` under them, make `automation` imply `ui`, add
   both to `default`.

## Core implementation

2. [x] Move the playback half of `src/audio/mod.rs` to
   `src/audio/playback.rs`, gated on `audio`, re-exported at the same paths.
3. [x] Gate `pub mod ui`, `CraftingUiPlugin` and its systems on `ui`.
4. [x] Gate the `Font` / `AudioSource` storage in `HeadlessPlugins`.
5. [x] Gate `UiPlugin` in `VoxelPlugin`, the prelude, `plugin_category` and
   the rustdoc links of `lib.rs`.
6. [x] `cargo check --lib` with: no default features; `items`;
   `items,crafting,mobs`; `audio`; `ui`; default; all features. Fix until
   all pass, then decide where `bevy_sprite` goes (design).

## Tests

7. [x] Gate the integration tests that use UI or audio types; add `ui` and
   `audio` to the `cfg` of the generated doc snippets.
8. [x] Add `headless_plugins_and_voxel_plugin_run_without_ui_and_audio`;
   name the existing audio test that covers "Requests without playback".

## Examples

9. [x] Add `ui` / `audio` to the `required-features` of the examples that
   need them; run `scripts/check-examples.sh`.

## Docs

10. [x] README, AGENTS.md, CONTRIBUTING, `docs/hud.md`, `llms.txt` if it
    lists features, `openspec/config.yaml`, CHANGELOG `[Unreleased]` with
    the migration note.

## Verify

11. [x] fmt, both clippy lanes, tests in the all-features, default and
    no-default lanes, `cargo doc` with `-D warnings` and all features (as
    CI and docs.rs build it), doctests, `cargo tree` for the two dependency
    scenarios, compile time of `cargo check --lib --no-default-features`
    before and after; write `verify-report.md`.
