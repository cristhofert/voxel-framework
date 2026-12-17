# Headless Specification

## Purpose

Define how a game's composition of framework plugins runs without a window,
GPU or audio device (`src/headless.rs`), for tests, smoke runs and tools.

Source of truth: this file. Last updated by archive of `audio-ui-features` on 2026-12-17.

## Requirements

### Requirement: Headless base plugins

The framework MUST provide `HeadlessPlugins`, a Bevy `PluginGroup` that a game
adds instead of `DefaultPlugins` so that its composition of framework plugins
builds and updates with no window, GPU or audio device. The group MUST supply
the task pools, `Time`, the frame count, the asset server, states, keyboard
and mouse `ButtonInput`, the `MouseMotion` and `MouseWheel` messages, and
storage for the `Mesh`, `Image` and `StandardMaterial` asset types with every
feature combination, for `Font` only with the `ui` feature, and for
`AudioSource` only with the `audio` feature. It MUST NOT register an asset type a plugin already registered.

#### Scenario: Full composition updates headless

- GIVEN an app with `HeadlessPlugins::default()`, `VoxelPlugin`,
  `GeneratorPlugin` with a generator, `PlayerPlugin`, `PausePlugin`, the
  stats, effects, content, lighting and day cycle plugins, and the plugins
  of the enabled features: `PauseMenuPlugin`, `VoxelHudPlugin` and the debug
  overlay with `ui`, `DefaultAudioPlugin` with `audio`, and the item,
  crafting and mob plugins
- WHEN the app is updated repeatedly
- THEN no system panics
- AND the chunk at the origin is generated and holds a `Chunk<V>`

#### Scenario: Keyboard input goes through Bevy's input path

- GIVEN the crate built with the `ui` feature and the headless composition
  with the pause menu in `Playing`
- WHEN a `KeyboardInput` message presses and then releases Escape
- THEN `PauseState` becomes `Paused`

#### Scenario: Mouse messages are registered

- GIVEN the headless composition
- WHEN a test writes `MouseMotion` and `MouseWheel` messages and updates
- THEN the update succeeds

#### Scenario: Headless app without UI and audio

- GIVEN the crate built with `--no-default-features`
- WHEN an app adds `HeadlessPlugins` and runs one update
- THEN the update MUST succeed and `Assets<Mesh>` MUST exist

### Requirement: Terrain generation can be turned off

`HeadlessPlugins::without_generation()` MUST keep `GeneratorSystems` from
running while leaving the generator plugins and resources in the app. The
framework MUST also expose this as `GenerationOffPlugin` for compositions
that do not use the group.

#### Scenario: No chunk is generated

- GIVEN the headless composition with `HeadlessPlugins::without_generation()`
- WHEN the app is updated twenty times
- THEN the generator is never called

#### Scenario: Chunks the test inserts are kept

- GIVEN the headless composition without generation
- AND a chunk the test spawned and registered at the origin, with Rock at
  `(0, 0, 0)`
- WHEN the app is updated
- THEN the chunk still holds Rock at `(0, 0, 0)`
