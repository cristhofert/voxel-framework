//! The headless composition: the framework's full game composition built on
//! `HeadlessPlugins` instead of `DefaultPlugins`, with no window, GPU or
//! audio device, and with terrain generation running or turned off.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use bevy::prelude::*;
use voxel_framework::prelude::*;

/// A generator that counts its calls and fills nothing.
struct CountingGenerator(Arc<AtomicUsize>);

impl ChunkGenerator<DefaultVoxel> for CountingGenerator {
    fn generate(&self, _coord: IVec3, _chunk: &mut Chunk<DefaultVoxel>) {
        self.0.fetch_add(1, Ordering::SeqCst);
    }
}

/// The composition a game would run on the desktop, minus `DefaultPlugins`.
/// Data is written under `dir`, never under the working directory.
fn game(app: &mut App, dir: &std::path::Path, calls: Arc<AtomicUsize>) {
    app.insert_resource(ChunkManager::new(1.0, 2.0))
        .add_plugins(VoxelPlugin::<DefaultVoxel>::new())
        .add_plugins(GeneratorPlugin::<DefaultVoxel>::new())
        .insert_resource(GeneratorResource::<DefaultVoxel> {
            generator: Arc::new(CountingGenerator(calls)),
        })
        .add_plugins(PlayerPlugin::<DefaultVoxel>::new())
        .add_plugins(PausePlugin)
        .add_plugins(VoxelStatsPlugin)
        .add_plugins(VoxelEffectsPlugin)
        .add_plugins(VoxelContentPlugin::<DefaultVoxel>::new())
        .add_plugins(SceneLightingPlugin)
        .add_plugins(HeadlampPlugin)
        .add_plugins(PlacedLightsPlugin)
        .add_plugins(DayCyclePlugin);
    #[cfg(feature = "ui")]
    app.add_plugins(PauseMenuPlugin)
        .add_plugins(VoxelHudPlugin)
        .add_plugins(DebugOverlayPlugin);
    #[cfg(feature = "audio")]
    app.add_plugins(DefaultAudioPlugin);
    #[cfg(feature = "items")]
    app.add_plugins(ItemContentPlugin::<DefaultItem>::new())
        .add_plugins(MiningInputPlugin::<DefaultVoxel, DefaultItem>::new())
        .add_plugins(PlacementInputPlugin::<DefaultVoxel, DefaultItem>::new())
        .add_plugins(DropsPlugin::<DefaultVoxel, DefaultItem>::new())
        .add_plugins(DropVisualPlugin::<DefaultItem>::new());
    #[cfg(all(feature = "items", feature = "ui"))]
    app.add_plugins(HotbarContentPlugin::<DefaultItem>::new());
    #[cfg(feature = "crafting")]
    app.add_plugins(CraftingPlugin::<DefaultItem>::new());
    #[cfg(all(feature = "crafting", feature = "ui"))]
    app.add_plugins(CraftingUiPlugin::<DefaultItem>::new());
    #[cfg(feature = "mobs")]
    app.add_plugins(MobPlugin::<DefaultVoxel>::new())
        .add_plugins(MobSpawnerPlugin::<DefaultVoxel>::new());
    app.insert_resource(WorldStorage::new(dir, "world"));
}

fn run_until(app: &mut App, frames: usize, done: impl Fn(&App) -> bool) -> bool {
    for _ in 0..frames {
        app.update();
        if done(app) {
            return true;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    false
}

#[test]
fn the_full_composition_runs_headless_and_generates_terrain() {
    let dir = tempfile::tempdir().unwrap();
    let calls = Arc::new(AtomicUsize::new(0));
    let mut app = App::new();
    app.add_plugins(HeadlessPlugins::default());
    game(&mut app, dir.path(), calls.clone());

    let generated = run_until(&mut app, 400, |app| loaded(app, IVec3::ZERO));

    assert!(
        generated,
        "the origin chunk should be generated in the headless app"
    );
    assert!(calls.load(Ordering::SeqCst) > 0);
}

fn loaded(app: &App, coord: IVec3) -> bool {
    app.world()
        .resource::<ChunkManager>()
        .get_entity(coord)
        .is_some_and(|entity| app.world().get::<Chunk<DefaultVoxel>>(entity).is_some())
}

#[test]
fn generation_can_be_turned_off() {
    let dir = tempfile::tempdir().unwrap();
    let calls = Arc::new(AtomicUsize::new(0));
    let mut app = App::new();
    app.add_plugins(HeadlessPlugins::without_generation());
    game(&mut app, dir.path(), calls.clone());

    for _ in 0..20 {
        app.update();
    }

    assert_eq!(calls.load(Ordering::SeqCst), 0);
}

#[test]
fn chunks_inserted_by_the_test_stay_when_generation_is_off() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = App::new();
    app.add_plugins(HeadlessPlugins::without_generation());
    game(&mut app, dir.path(), Arc::new(AtomicUsize::new(0)));
    let mut chunk = Chunk::<DefaultVoxel>::new();
    chunk.set(0, 0, 0, DefaultVoxel::Stone);
    let entity = app.world_mut().spawn(chunk).id();
    app.world_mut()
        .resource_mut::<ChunkManager>()
        .register(IVec3::ZERO, entity);

    for _ in 0..5 {
        app.update();
    }

    let chunk = app.world().get::<Chunk<DefaultVoxel>>(entity).unwrap();
    assert_eq!(chunk.get(0, 0, 0), DefaultVoxel::Stone);
}

/// A key press as the window would report it: `InputPlugin` turns it into
/// `ButtonInput<KeyCode>` in `PreUpdate`, as on the desktop.
#[cfg(feature = "ui")]
fn key_message(
    key: KeyCode,
    state: bevy::input::ButtonState,
) -> bevy::input::keyboard::KeyboardInput {
    bevy::input::keyboard::KeyboardInput {
        key_code: key,
        logical_key: bevy::input::keyboard::Key::Escape,
        state,
        text: None,
        repeat: false,
        window: Entity::PLACEHOLDER,
    }
}

/// The pause menu is part of the built-in UI.
#[cfg(feature = "ui")]
#[test]
fn keyboard_input_reaches_the_pause_menu() {
    use bevy::input::ButtonState;
    let dir = tempfile::tempdir().unwrap();
    let mut app = App::new();
    app.add_plugins(HeadlessPlugins::without_generation());
    game(&mut app, dir.path(), Arc::new(AtomicUsize::new(0)));
    app.update();
    assert_eq!(
        *app.world().resource::<State<PauseState>>().get(),
        PauseState::Playing
    );

    app.world_mut()
        .write_message(key_message(KeyCode::Escape, ButtonState::Pressed));
    app.update();
    app.world_mut()
        .write_message(key_message(KeyCode::Escape, ButtonState::Released));
    app.update();

    assert_eq!(
        *app.world().resource::<State<PauseState>>().get(),
        PauseState::Paused
    );
}

#[test]
fn mouse_messages_are_registered() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = App::new();
    app.add_plugins(HeadlessPlugins::without_generation());
    game(&mut app, dir.path(), Arc::new(AtomicUsize::new(0)));
    app.update();

    app.world_mut()
        .write_message(bevy::input::mouse::MouseMotion {
            delta: Vec2::new(3.0, 0.0),
        });
    app.world_mut()
        .write_message(bevy::input::mouse::MouseWheel {
            unit: bevy::input::mouse::MouseScrollUnit::Line,
            x: 0.0,
            y: -1.0,
            window: Entity::PLACEHOLDER,
        });
    app.update();

    assert!(app.world().contains_resource::<ButtonInput<MouseButton>>());
    assert!(app.world().contains_resource::<Time>());
}

/// Without `ui` and `audio`, `HeadlessPlugins` still provides the asset
/// storage the world needs, and the convenience bundle builds without the
/// built-in UI.
#[cfg(not(any(feature = "ui", feature = "audio")))]
#[test]
fn headless_plugins_and_voxel_plugin_run_without_ui_and_audio() {
    let mut app = App::new();
    app.add_plugins(HeadlessPlugins::without_generation())
        .insert_resource(WorldStorage::disabled())
        .add_plugins(VoxelPlugin::<DefaultVoxel>::new())
        .add_plugins(PausePlugin);
    app.update();

    assert!(app.world().contains_resource::<Assets<Mesh>>());
    // `SfxPlugin`, part of the bundle, still registers the sound requests.
    assert!(app.world().contains_resource::<SfxConfig>());
    #[cfg(feature = "items")]
    assert!(app.world().contains_resource::<HotbarState>());
}
