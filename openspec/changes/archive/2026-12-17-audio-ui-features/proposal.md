# Proposal: `audio` and `ui` Cargo features

## Intent

Every game built on the framework compiles Bevy's audio stack (`bevy_audio`,
`vorbis`: `rodio`, `cpal`, `lewton`, and on Linux `alsa-sys`, which needs the
ALSA development package to build) and its UI stack (`bevy_ui`,
`bevy_ui_render`, `bevy_text`, `bevy_sprite`: `taffy`, `cosmic-text`,
`fontdb`, `swash`, plus two embedded Noto fonts), even a dedicated server, a
headless tool, or a game with its own UI and sound. Item I4 of the
2026-12-14 audit (`AUDIT.md`) asks to put both behind Cargo features that
are on by default.

## Scope

- New feature `audio`: Bevy's `bevy_audio` and `vorbis`, and the playback
  half of `src/audio/`: `DefaultAudioPlugin` and the low-pass backend.
- New feature `ui`: Bevy's `bevy_ui`, `bevy_ui_render`, `bevy_text`,
  `bevy_sprite`, the `ttf-parser` dependency, the whole `src/ui/` module and
  `CraftingUiPlugin`.
- Both in `default`, so a game with default features sees no change.
- What stays available without them, because games use it from gameplay
  code: `SfxPlugin`, `SfxEvent`, `SfxRequest`, `PitchedSfxRequest`,
  `SfxConfig`, `SfxFilter` (data and messages only; `SfxPlugin` already
  plays nothing),
  `AutomationId`, `PausePlugin` / `PauseState`, `SettingsPlugin` and the
  setting registry, the item hotbar logic (`HotbarPlugin`, `HotbarState`).
- `automation` implies `ui` (its `ui_list` / `ui_activate` steps read Bevy
  UI).
- `VoxelPlugin` adds `UiPlugin` only with `ui`. `HeadlessPlugins` registers
  `Font` only with `ui` and `AudioSource` only with `audio`.

Out of scope: splitting `hud.rs` / `player/mod.rs` / `pause_menu.rs`, a
workspace of several crates (later steps of I4), and features for other
presentation modules (skybox, particles, fragments, lighting), which use
only `bevy_pbr` / `bevy_render` that the voxel world needs anyway.

## Consumer impact

- **Default features:** none. `default` gains `audio` and `ui`; every name
  keeps its path.
- **`default-features = false`:** breaking. A game that turns the defaults
  off and uses the built-in UI (`UiPlugin`, HUD, hotbar UI, pause menu,
  fonts, visor, crafting UI) or `DefaultAudioPlugin` must add
  `ui` and/or `audio` to its features. The compiler names every missing
  item. `VoxelPlugin` still compiles without `ui`, but then draws no
  crosshair, loading screen or hotbar.
- Released as **0.16.0** (a 0.x minor, as the audit planned).

Affected modules: `audio`, `ui`, `crafting` (UI plugin), `automation`,
`headless`, `lib.rs` (bundles), `prelude`, `plugin_category`; `Cargo.toml`
features and example `required-features`.

## Alternatives considered

- **One `presentation` feature for both.** Simpler, but a game with its own
  UI and Bevy's audio (or the reverse) is a common split; two features cost
  little more.
- **Gate the audio messages too.** Gameplay code (`items/drops.rs`,
  `player`) writes `SfxRequest`; gating it would spread `cfg` through
  gameplay and break games that only write requests to their own backend.
- **Leave defaults off.** Would break every game; the audit asked for
  default-on.

## Rollback

No persistence format or public trait changes. Rolling back removes the two
features and the `cfg`s; games that added `audio` / `ui` to their feature
list would then fail with "unknown feature", so a rollback after release
would keep both names as empty features for one minor.
