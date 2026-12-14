# Headless composition for game tests

Issue #197. A game that wants integration tests of its real composition (the
plugins it adds on the desktop) has to replace `DefaultPlugins` with a hand
built list: task pools, assets, states, `Time`, keyboard and mouse
`ButtonInput`, the `MouseMotion` and `MouseWheel` messages, storage for the
asset types the render, UI and audio plugins touch, and a way to stop
`GeneratorSystems` when terrain should not be generated. Each test file copies
that list, the copies drift whenever a framework plugin starts reading another
resource, and some of the plumbing leaks into the game's production app
builder. The framework's own helpers (`test_support`) are `pub(crate)` and
cover unit tests of world functions, not app composition.

## Scope

- New module `headless` with:
  - `HeadlessPlugins`, a Bevy `PluginGroup` that stands in for
    `DefaultPlugins`: Bevy's `TaskPoolPlugin`, `FrameCountPlugin`,
    `TimePlugin`, `ScheduleRunnerPlugin`, `AssetPlugin`, `StatesPlugin` and
    `InputPlugin`, plus `HeadlessAssetsPlugin`.
    `HeadlessPlugins::default()` keeps terrain generation running;
    `HeadlessPlugins::without_generation()` also adds `GenerationOffPlugin`.
  - `HeadlessAssetsPlugin`: registers `Mesh`, `Image`, `StandardMaterial`,
    `Font` and `AudioSource` storage when no other plugin did.
  - `GenerationOffPlugin`: `GeneratorSystems` never runs.
- Re-exported from the prelude.
- The framework's integration test `tests/headless.rs` builds a composition
  close to `minetest` (bundle, generator, player, pause menu, audio, HUD,
  stats, effects, content, lighting, day cycle, debug overlay, and the
  `items` / `crafting` / `mobs` plugins of the enabled features) on the group.

Out of scope:

- Redirecting saved data (#196). The group does not change where
  `PlayerPlugin`, `PersistencePlugin` or `SettingsPlugin` write; tests point
  `WorldDataDir` / `PersistenceConfig` at a temporary directory as today.
- Plugin dependency cleanup (#180). The group supplies Bevy's resources, not
  framework plugins a composition forgot to add.
- Making `test_support` public: its helpers build bare `World`s for unit
  tests of world functions, not apps.
- Drawing, sound and real asset decoding: nothing is rendered, played or
  decoded headless.

Affected: new `src/headless.rs`, `src/lib.rs`, `src/prelude.rs`,
`src/plugin_category.rs`, `tests/headless.rs`, README, AGENTS.md, CHANGELOG,
CONTRACT.md (no rule changes; section 10 unaffected).

## Consumer impact

Additive. A game replaces its hand-built test plugin list with
`HeadlessPlugins::default()` or `HeadlessPlugins::without_generation()` and
can remove input/time resources and the `AsyncComputeTaskPool::try_get()` run
condition from its production app builder, since the task pool now always
exists in tests. Nothing changes for apps that do not add the group.

## Tradeoffs

- A `PluginGroup` rather than a single plugin: it is what replaces
  `DefaultPlugins` in a game's builder, members can be swapped with
  `.set(..)` / `.disable::<..>()`, and it does not collide with a game that
  adds one of Bevy's plugins itself (the group is the only base set).
- Registering empty asset storage instead of running Bevy's render, text and
  audio plugins headless: a headless wgpu backend still needs a window
  plugin, is slow to start and is not available on every CI runner. Empty
  storage is what the framework's own unit tests already use.
- Generation off is a run condition on the existing `GeneratorSystems` set,
  not a removal of `GeneratorPlugin`: the composition stays the same as on
  the desktop, which is the point of the request.

Rollback: revert the PR; no persistence or trait is touched.
