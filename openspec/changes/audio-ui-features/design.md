# Design: `audio` and `ui` Cargo features

## Cargo features

```toml
[features]
default = ["items", "crafting", "mobs", "audio", "ui"]
audio = ["bevy/bevy_audio", "bevy/vorbis"]
ui = ["bevy/bevy_ui", "bevy/bevy_ui_render", "bevy/bevy_text", "bevy/bevy_sprite", "dep:ttf-parser"]
automation = ["ui", "bevy/bevy_remote", "bevy/png"]
```

The always-on Bevy features become `bevy_asset`, `bevy_render`, `bevy_pbr`,
`bevy_core_pipeline`, `multi_threaded`, `bevy_state`. `ttf-parser` becomes
optional: only `src/ui/fonts.rs` reads it.

`bevy_sprite` is used only by `src/ui/visor_smoothing.rs` (`BorderRect`),
so it moves to `ui`. If a non-UI build fails without it (another Bevy
feature needing it), it goes back to the always-on list and the spec's
dependency scenario is adjusted; the check in task 6 decides.

The dev-dependency on Bevy keeps its own feature list: tests of the UI and
audio run only when the crate features are on (their modules are gated), so
the dev-dependency needs no change.

## Where the `cfg`s go

| Item | Gate | Why |
|---|---|---|
| `pub mod ui` in `lib.rs` | `ui` | The whole module draws with Bevy UI. Nothing outside it but the prelude, `plugin_category`, the bundles, `crafting` and `automation` names it. |
| `CraftingUiPlugin` and its systems (`src/crafting/mod.rs`) | `ui` | The rest of `crafting` (registry, `CraftingPlugin`) is logic. |
| `automation` runtime | via `automation` → `ui` | `ui_list` / `ui_activate` read `Node` / `Interaction`. `AutomationId` stays ungated (spec: available with every feature combination). |
| `DefaultAudioPlugin`, `SfxCounter`, the low-pass backend (`LowPassSfx`, `LowPassSource`, caches, systems), `play_sfx_system` | `audio` | Everything that names `bevy::audio`. |
| `SfxPlugin`, `SfxEvent`, `SfxRequest`, `PitchedSfxRequest`, `SfxConfig`, `SfxFilter`, the `*_sfx_system`s | none | Messages and data that gameplay (`items/drops.rs`, `player`) and `settings.rs` use; `SfxPlugin` never touched the backend. `SfxFilter` is plain data a game may write from gameplay code. |
| `VoxelPlugin` adding `UiPlugin` | `ui` | Like the existing `#[cfg(feature = "items")]` for `HotbarPlugin`. |
| `HeadlessPlugins`: `init_asset_once::<Font>` / `::<AudioSource>` | `ui` / `audio` | The types do not exist otherwise. |
| Prelude and `plugin_category` entries | same gate as the item | Re-exports of gated items. |
| Rustdoc mentions in `lib.rs` | `cfg_attr(feature = …, doc = …)` as already done for `items` | Intra-doc links to gated items would break `cargo doc --no-default-features`. |

Since `audio/mod.rs` mixes both halves in one 1,735-line file, the playback
half moves to `src/audio/playback.rs` (gated as one module) instead of a
`cfg` on every item. The public paths stay `voxel_framework::audio::…`
through `pub use playback::DefaultAudioPlugin;`.

## System and plugin order

No system changes set or order. With `ui` off, `UiPlugin` (crosshair,
loading screen, hotbar UI) is not added by `VoxelPlugin`; the systems it
would add are presentation-only and nothing else orders against them.

`PauseMenuPlugin` (in `ui`) adds `PausePlugin` when missing; without `ui` a
game adds `PausePlugin` itself, which is already the documented path for a
game with its own pause screen.

## Generic types

No new trait or generic parameter. `CraftingUiPlugin<I>` keeps its
signature under the gate.

## Examples

`check-examples.sh` checks each example with exactly its
`required-features`. Every graphical example uses UI, so `ui` is added to
their `required-features`; `audio` to those that add `DefaultAudioPlugin`.
The headless examples that do not draw (`content_definitions`,
`stats_definitions`, `effect_definitions`) keep theirs. `hud` uses
`VoxelHudPlugin`, so it gets `ui` and loses its "feature-independent"
label.

## Tests

- Unit tests inside `src/ui/` and the playback tests move with their
  modules and run when the feature is on.
- Integration tests (`tests/`) that use UI types get
  `#![cfg(feature = "ui")]` or per-test gates.
- `tests/doc_snippets.rs` already requires `items,crafting,mobs`; it adds
  `ui` and `audio` to its file-level `cfg` (generator header).
- Tests for the scenarios:
  - "Requests without playback": the existing
    `sfx_plugin_turns_world_messages_into_requests_on_its_own` (audio unit
    tests) already writes `VoxelPlaced` with only `SfxPlugin` and asserts
    the `BlockPlace` request; it runs in every lane, the no-default one
    included, so it covers the scenario without a copy.
  - "Bundle without the UI" and "Headless app without UI and audio": one
    new integration test,
    `headless_plugins_and_voxel_plugin_run_without_ui_and_audio`
    (`tests/headless.rs`, `#[cfg(not(any(feature = "ui", feature =
    "audio")))]`), run by the no-default lane.
  - The two dependency-graph scenarios are checked with `cargo tree` in the
    verify report (a test cannot list the graph without running cargo).

## CI

The existing lanes already cover both sides: `--all-features` and default
(features on), `--no-default-features` (features off). Nothing to add. The
Linux lanes still install ALSA because the default lanes need it.

## Documentation

README features table and the paragraph on bundles, AGENTS.md features
table and the `VoxelPlugin` line, CONTRIBUTING "Bevy features used",
`docs/hud.md` (needs `ui`), CHANGELOG `[Unreleased]` with a migration note
for `default-features = false`, `openspec/config.yaml` context line.
