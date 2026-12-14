# Design — headless composition

## Module and types

`src/headless.rs`, public, not feature gated (like `AutomationId`, it costs
nothing unless added). Three items, all re-exported from the prelude:

- `HeadlessPlugins { generation: bool }` (private field), `Default` →
  generation on, `without_generation()` → off, `generation()` getter.
  `impl PluginGroup` builds, in order: `TaskPoolPlugin::default()`,
  `FrameCountPlugin`, `TimePlugin`, `ScheduleRunnerPlugin::default()`,
  `AssetPlugin::default()`, `StatesPlugin`, `InputPlugin`,
  `HeadlessAssetsPlugin`, and `GenerationOffPlugin` when generation is off.
  The first four are exactly Bevy's `MinimalPlugins`; listing them instead of
  nesting `MinimalPlugins` keeps each member individually replaceable through
  `.set` / `.disable`.
- `HeadlessAssetsPlugin`: `init_asset` for `Mesh`, `Image`,
  `StandardMaterial`, `Font`, `AudioSource`, each guarded by
  `contains_resource::<Assets<A>>()`, because `init_asset` replaces existing
  storage. The list is what the framework's plugins create or load
  (`grep Assets<` over `src/`); `ChunkMaterial` and `LowPassSfx` are
  registered by their own plugins (`MaterialPlugin` and
  `DefaultAudioPlugin::finish`, which skips when Bevy's `AudioPlugin` is
  absent).
- `GenerationOffPlugin`: `configure_sets(Update, GeneratorSystems.run_if(|| false))`.

No generic parameter: nothing here depends on `V` or `I`.

## Schedule

No framework system changes order. `GenerationOffPlugin` adds a run
condition to the existing `GeneratorSystems` set in `Update`; systems ordered
`.after(GeneratorSystems)` (meshing, occlusion, loading progress, fragments)
keep their order and still run.

## Decisions

1. **PluginGroup, not a plugin.** It is the drop-in replacement for
   `DefaultPlugins`, the slot every game already has in its builder.
2. **No headless renderer.** Bevy's render plugins with no backend still need
   `WindowPlugin` and a GPU-less wgpu setup, slow to start and unreliable on
   CI. The framework's systems only need the asset storage to exist.
3. **Generation off by run condition.** Removing `GeneratorPlugin` would make
   the test composition differ from the desktop one; the issue asks for the
   same composition with generation on or off.
4. **Asset loads are not decoded.** No loader is registered for fonts or
   audio, so `AssetServer::load` returns handles that never finish. The
   framework treats an unloaded handle as "not yet" everywhere, which the
   test composition confirms.
5. **Persistence untouched.** Where data is written is #196's work; the test
   sets `WorldDataDir` to a temporary directory.

## Plugin categories

`HeadlessAssetsPlugin` and `GenerationOffPlugin` are Convenience plugins
(test and prototyping helpers that adapt existing pieces); they get the
marker impls in `src/plugin_category.rs`. `HeadlessPlugins` is a group, not a
`Plugin`, so it has no marker.
