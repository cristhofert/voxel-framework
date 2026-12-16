//! A stand-in for Bevy's `DefaultPlugins` that runs the framework's game
//! composition without a window, a GPU or an audio device.
//!
//! Integration tests, smoke runs and tools build the same app as the desktop
//! game, with [`HeadlessPlugins`] in place of `DefaultPlugins`:
//!
//! ```rust,no_run
//! use bevy::prelude::*;
//! use voxel_framework::prelude::*;
//!
//! /// Everything the game adds on top of Bevy's base plugins.
//! fn game(app: &mut App) {
//!     app.add_plugins(VoxelPlugin::<DefaultVoxel>::new())
//!         .add_plugins(PlayerPlugin::<DefaultVoxel>::new());
//! }
//!
//! // Desktop: `app.add_plugins(DefaultPlugins)`. Test:
//! let mut app = App::new();
//! app.add_plugins(HeadlessPlugins::default());
//! game(&mut app);
//! app.update();
//! ```
//!
//! [`HeadlessPlugins`] supplies what the framework's plugins read from Bevy:
//! the task pools (terrain generation runs on the async compute pool), time,
//! frame count, assets, states, keyboard and mouse input with the
//! `MouseMotion` and `MouseWheel` messages, and empty storage for the asset
//! types the render, UI and audio plugins create (`Mesh`, `Image`,
//! `StandardMaterial`, and `Font` with the `ui` feature, `AudioSource` with
//! the `audio` feature). Nothing is drawn, played or
//! decoded. [`HeadlessPlugins::without_generation`] keeps
//! [`GeneratorSystems`] from running, for
//! tests that insert their own chunks.

use bevy::app::{PluginGroup, PluginGroupBuilder, ScheduleRunnerPlugin, TaskPoolPlugin};
use bevy::asset::{Asset, AssetApp, AssetPlugin, Assets};
#[cfg(feature = "audio")]
use bevy::audio::AudioSource;
use bevy::diagnostic::FrameCountPlugin;
use bevy::image::Image;
use bevy::input::InputPlugin;
use bevy::mesh::Mesh;
use bevy::pbr::StandardMaterial;
use bevy::prelude::*;
use bevy::state::app::StatesPlugin;
#[cfg(feature = "ui")]
use bevy::text::Font;
use bevy::time::TimePlugin;

use crate::generator::GeneratorSystems;

/// Bevy's base plugins for an app with no window, GPU or audio device.
///
/// Add it instead of `DefaultPlugins`, before the framework's plugins. It
/// contains Bevy's `TaskPoolPlugin`, `FrameCountPlugin`, `TimePlugin`,
/// `ScheduleRunnerPlugin`, `AssetPlugin`, `StatesPlugin` and `InputPlugin`,
/// plus [`HeadlessAssetsPlugin`]. Each can be replaced or disabled like any
/// Bevy plugin group member, for example
/// `HeadlessPlugins::default().set(AssetPlugin { .. })`.
///
/// With [`HeadlessPlugins::default`] terrain generation runs as on the
/// desktop. [`HeadlessPlugins::without_generation`] also adds
/// [`GenerationOffPlugin`].
///
/// The group does not redirect saved data: plugins that write under
/// `worlds/<name>/` still do. Point their directories at a temporary one in
/// tests.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HeadlessPlugins {
    generation: bool,
}

impl Default for HeadlessPlugins {
    /// Terrain generation runs.
    fn default() -> Self {
        Self { generation: true }
    }
}

impl HeadlessPlugins {
    /// The headless plugins with terrain generation turned off: requested
    /// chunks are never generated or restored from disk, and chunks the test
    /// spawns and registers stay as they are.
    pub fn without_generation() -> Self {
        Self { generation: false }
    }

    /// Whether terrain generation runs.
    pub fn generation(&self) -> bool {
        self.generation
    }
}

impl PluginGroup for HeadlessPlugins {
    fn build(self) -> PluginGroupBuilder {
        let group = PluginGroupBuilder::start::<Self>()
            .add(TaskPoolPlugin::default())
            .add(FrameCountPlugin)
            .add(TimePlugin)
            .add(ScheduleRunnerPlugin::default())
            .add(AssetPlugin::default())
            .add(StatesPlugin)
            .add(InputPlugin)
            .add(HeadlessAssetsPlugin);
        if self.generation {
            group
        } else {
            group.add(GenerationOffPlugin)
        }
    }
}

/// Registers empty storage for the asset types the framework's render, UI
/// and audio plugins create or load, so they run without Bevy's render, text
/// and audio plugins.
///
/// Registers `Mesh`, `Image`, `StandardMaterial`, `Font` (feature `ui`) and
/// `AudioSource` (feature `audio`), each only if no other plugin registered it already. Needs `AssetPlugin`.
/// Part of [`HeadlessPlugins`].
pub struct HeadlessAssetsPlugin;

impl Plugin for HeadlessAssetsPlugin {
    fn build(&self, app: &mut App) {
        init_asset_once::<Mesh>(app);
        init_asset_once::<Image>(app);
        init_asset_once::<StandardMaterial>(app);
        #[cfg(feature = "ui")]
        init_asset_once::<Font>(app);
        #[cfg(feature = "audio")]
        init_asset_once::<AudioSource>(app);
    }
}

/// Registering an asset type twice would replace its storage.
fn init_asset_once<A: Asset>(app: &mut App) {
    if !app.world().contains_resource::<Assets<A>>() {
        app.init_asset::<A>();
    }
}

/// Keeps [`GeneratorSystems`] from running: no chunk is generated or
/// restored from disk, whatever streaming requests.
///
/// Part of [`HeadlessPlugins::without_generation`]; a game may also add it on
/// its own. The generator plugins and their resources stay in the app, so the
/// composition is the same as with generation on.
pub struct GenerationOffPlugin;

impl Plugin for GenerationOffPlugin {
    fn build(&self, app: &mut App) {
        app.configure_sets(Update, GeneratorSystems.run_if(|| false));
    }
}
