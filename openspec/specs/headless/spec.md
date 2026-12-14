# Headless Specification

## Purpose

Define how a game's composition of framework plugins runs without a window,
GPU or audio device (`src/headless.rs`), for tests, smoke runs and tools.

Source of truth: this file. Last updated by archive of `headless-composition` on 2026-12-14.

## Requirements

### Requirement: Headless base plugins

The framework MUST provide `HeadlessPlugins`, a Bevy `PluginGroup` that a game
adds instead of `DefaultPlugins` so that its composition of framework plugins
builds and updates with no window, GPU or audio device. The group MUST supply
the task pools, `Time`, the frame count, the asset server, states, keyboard
and mouse `ButtonInput`, the `MouseMotion` and `MouseWheel` messages, and
storage for the `Mesh`, `Image`, `StandardMaterial`, `Font` and `AudioSource`
asset types. It MUST NOT register an asset type a plugin already registered.

#### Scenario: Full composition updates headless

- GIVEN an app with `HeadlessPlugins::default()`, `VoxelPlugin`,
  `GeneratorPlugin` with a generator, `PlayerPlugin`, `PauseMenuPlugin`,
  `DefaultAudioPlugin`, `VoxelHudPlugin`, the stats, effects, content,
  lighting, day cycle and debug overlay plugins, and the item, crafting and
  mob plugins of the enabled features
- WHEN the app is updated repeatedly
- THEN no system panics
- AND the chunk at the origin is generated and holds a `Chunk<V>`

#### Scenario: Keyboard input goes through Bevy's input path

- GIVEN the headless composition with the pause menu in `Playing`
- WHEN a `KeyboardInput` message presses and then releases Escape
- THEN `PauseState` becomes `Paused`

#### Scenario: Mouse messages are registered

- GIVEN the headless composition
- WHEN a test writes `MouseMotion` and `MouseWheel` messages and updates
- THEN the update succeeds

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
