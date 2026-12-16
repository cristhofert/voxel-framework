//! Official plugin category marker traits.
//!
//! `voxel-framework` exposes a flat catalog of Bevy plugins. These marker
//! traits document each plugin's primary architectural responsibility without
//! changing Bevy's normal [`Plugin`] composition model.
//!
//! A plugin should normally belong to exactly one category:
//!
//! - [`EnginePlugin`] — foundation for streamable/renderable voxel worlds.
//! - [`WorldDataPlugin`] — chunk sources, generation, persistence, and world
//!   lifecycle data.
//! - [`GameplayPlugin`] — reusable game rules and interactions.
//! - [`DefaultImplementationPlugin`] — replaceable UI/audio/visual defaults.
//! - [`ConveniencePlugin`] — compatibility bundles, input adapters, recipes,
//!   and prototyping helpers.
//!
//! New domain behavior should not start as [`ConveniencePlugin`]. Convenience
//! plugins should compose or adapt plugins from the stricter categories.

use bevy::app::Plugin;

#[cfg(feature = "audio")]
use crate::audio::DefaultAudioPlugin;
use crate::audio::SfxPlugin;
use crate::content::VoxelContentPlugin;
#[cfg(feature = "items")]
use crate::content::{BlockDropContentPlugin, ItemContentPlugin};
#[cfg(feature = "crafting")]
use crate::crafting::CraftingPlugin;
#[cfg(all(feature = "crafting", feature = "ui"))]
use crate::crafting::CraftingUiPlugin;
use crate::effects::VoxelEffectsPlugin;
use crate::fragments::FragmentPlugin;
use crate::generator::{GeneratorPlugin, MultiGeneratorPlugin};
use crate::interaction::{AreaMiningPlugin, MiningOverlayPlugin, MiningPlugin, PlacementPlugin};
#[cfg(feature = "items")]
use crate::interaction::{MiningInputPlugin, PlacementInputPlugin};
#[cfg(feature = "items")]
use crate::items::{
    DeathDropsPlugin, DropVisualPlugin, DropsPlugin, HotbarLayoutPlugin, HotbarPlugin, ItemType,
};
use crate::lighting::DayCyclePlugin;
use crate::lighting::{HeadlampPlugin, PlacedLightsPlugin, SceneLightingPlugin};
use crate::mesh::MeshPlugin;
#[cfg(feature = "mobs")]
use crate::mobs::{MobPlugin, MobSpawnerPlugin};
use crate::particles::AmbientParticlesPlugin;
use crate::pause::PausePlugin;
use crate::player::PlayerPlugin;
use crate::render::RenderPlugin;
use crate::settings::SettingsPlugin;
use crate::skybox::SkyboxPlugin;
use crate::stats::VoxelStatsPlugin;
#[cfg(feature = "ui")]
use crate::ui::{
    CrosshairPlugin, DebugOverlayPlugin, LoadingScreenPlugin, PauseMenuPlugin, UiPlugin,
    VoxelHudPlugin,
};
#[cfg(all(feature = "items", feature = "ui"))]
use crate::ui::{HotbarContentPlugin, HotbarUiPlugin, PickupNotificationPlugin};
use crate::voxel::VoxelType;
use crate::world::manifest::WorldManifestPlugin;
use crate::world::{
    LoadingPlugin, OcclusionPlugin, PersistencePlugin, WorldClockPlugin, WorldConfigPlugin,
    WorldPlugin,
};

/// Marker for plugins that are part of the `voxel-framework` plugin catalog.
pub trait VoxelFrameworkPlugin: Plugin {}

/// Foundation/infrastructure plugins for streamable, renderable voxel worlds.
pub trait EnginePlugin: VoxelFrameworkPlugin {}

/// Chunk source, generation, persistence, and world lifecycle data plugins.
pub trait WorldDataPlugin: VoxelFrameworkPlugin {}

/// Reusable game rules and interaction plugins.
pub trait GameplayPlugin: VoxelFrameworkPlugin {}

/// Replaceable UI, audio, visual, and presentation default plugins.
pub trait DefaultImplementationPlugin: VoxelFrameworkPlugin {}

/// Exceptional compatibility, bundle, input-adapter, recipe, or prototype helper plugins.
pub trait ConveniencePlugin: VoxelFrameworkPlugin {}

impl VoxelFrameworkPlugin for WorldPlugin {}
impl EnginePlugin for WorldPlugin {}

impl VoxelFrameworkPlugin for PausePlugin {}
impl EnginePlugin for PausePlugin {}

impl VoxelFrameworkPlugin for WorldClockPlugin {}
impl EnginePlugin for WorldClockPlugin {}

impl VoxelFrameworkPlugin for WorldConfigPlugin {}
impl EnginePlugin for WorldConfigPlugin {}

impl<V: VoxelType> VoxelFrameworkPlugin for RenderPlugin<V> {}
impl<V: VoxelType> EnginePlugin for RenderPlugin<V> {}

impl<V: VoxelType> VoxelFrameworkPlugin for MeshPlugin<V> {}
impl<V: VoxelType> EnginePlugin for MeshPlugin<V> {}

impl<V: VoxelType> VoxelFrameworkPlugin for OcclusionPlugin<V> {}
impl<V: VoxelType> EnginePlugin for OcclusionPlugin<V> {}

impl VoxelFrameworkPlugin for LoadingPlugin {}
impl EnginePlugin for LoadingPlugin {}

impl<V: VoxelType> VoxelFrameworkPlugin for GeneratorPlugin<V> {}
impl<V: VoxelType> WorldDataPlugin for GeneratorPlugin<V> {}

impl<V: VoxelType> VoxelFrameworkPlugin for MultiGeneratorPlugin<V> {}
impl<V: VoxelType> WorldDataPlugin for MultiGeneratorPlugin<V> {}

impl<V: VoxelType> VoxelFrameworkPlugin for PersistencePlugin<V> {}
impl<V: VoxelType> WorldDataPlugin for PersistencePlugin<V> {}

impl<V: VoxelType> VoxelFrameworkPlugin for VoxelContentPlugin<V> {}
impl<V: VoxelType> GameplayPlugin for VoxelContentPlugin<V> {}

impl VoxelFrameworkPlugin for VoxelStatsPlugin {}
impl GameplayPlugin for VoxelStatsPlugin {}

impl VoxelFrameworkPlugin for VoxelEffectsPlugin {}
impl GameplayPlugin for VoxelEffectsPlugin {}

#[cfg(feature = "items")]
impl<I: ItemType> VoxelFrameworkPlugin for ItemContentPlugin<I> {}
#[cfg(feature = "items")]
impl<I: ItemType> GameplayPlugin for ItemContentPlugin<I> {}

#[cfg(feature = "items")]
impl<I: ItemType> VoxelFrameworkPlugin for BlockDropContentPlugin<I> {}
#[cfg(feature = "items")]
impl<I: ItemType> GameplayPlugin for BlockDropContentPlugin<I> {}

impl VoxelFrameworkPlugin for WorldManifestPlugin {}
impl WorldDataPlugin for WorldManifestPlugin {}

impl VoxelFrameworkPlugin for MiningPlugin {}
impl GameplayPlugin for MiningPlugin {}

impl VoxelFrameworkPlugin for AreaMiningPlugin {}
impl GameplayPlugin for AreaMiningPlugin {}

impl VoxelFrameworkPlugin for PlacementPlugin {}
impl GameplayPlugin for PlacementPlugin {}

impl<V: VoxelType> VoxelFrameworkPlugin for PlayerPlugin<V> {}
impl<V: VoxelType> GameplayPlugin for PlayerPlugin<V> {}

#[cfg(feature = "items")]
impl VoxelFrameworkPlugin for HotbarPlugin {}
#[cfg(feature = "items")]
impl GameplayPlugin for HotbarPlugin {}

#[cfg(feature = "items")]
impl VoxelFrameworkPlugin for HotbarLayoutPlugin {}
#[cfg(feature = "items")]
impl GameplayPlugin for HotbarLayoutPlugin {}

#[cfg(feature = "items")]
impl<V: VoxelType, I: ItemType> VoxelFrameworkPlugin for DropsPlugin<V, I> {}
#[cfg(feature = "items")]
impl<V: VoxelType, I: ItemType> GameplayPlugin for DropsPlugin<V, I> {}

#[cfg(feature = "items")]
impl<I: ItemType> VoxelFrameworkPlugin for DeathDropsPlugin<I> {}
#[cfg(feature = "items")]
impl<I: ItemType> GameplayPlugin for DeathDropsPlugin<I> {}

#[cfg(feature = "items")]
impl<I: ItemType> VoxelFrameworkPlugin for DropVisualPlugin<I> {}
#[cfg(feature = "items")]
impl<I: ItemType> DefaultImplementationPlugin for DropVisualPlugin<I> {}

#[cfg(feature = "crafting")]
impl<I: ItemType> VoxelFrameworkPlugin for CraftingPlugin<I> {}
#[cfg(feature = "crafting")]
impl<I: ItemType> GameplayPlugin for CraftingPlugin<I> {}

#[cfg(feature = "mobs")]
impl<V: VoxelType> VoxelFrameworkPlugin for MobPlugin<V> {}
#[cfg(feature = "mobs")]
impl<V: VoxelType> GameplayPlugin for MobPlugin<V> {}
#[cfg(feature = "mobs")]
impl<V: VoxelType> VoxelFrameworkPlugin for MobSpawnerPlugin<V> {}
#[cfg(feature = "mobs")]
impl<V: VoxelType> GameplayPlugin for MobSpawnerPlugin<V> {}

impl VoxelFrameworkPlugin for FragmentPlugin {}
impl DefaultImplementationPlugin for FragmentPlugin {}

impl VoxelFrameworkPlugin for AmbientParticlesPlugin {}
impl DefaultImplementationPlugin for AmbientParticlesPlugin {}

impl VoxelFrameworkPlugin for MiningOverlayPlugin {}
impl DefaultImplementationPlugin for MiningOverlayPlugin {}

impl VoxelFrameworkPlugin for SkyboxPlugin {}
impl DefaultImplementationPlugin for SkyboxPlugin {}

impl VoxelFrameworkPlugin for SfxPlugin {}
impl DefaultImplementationPlugin for SfxPlugin {}

#[cfg(feature = "audio")]
impl VoxelFrameworkPlugin for DefaultAudioPlugin {}
#[cfg(feature = "audio")]
impl DefaultImplementationPlugin for DefaultAudioPlugin {}

#[cfg(feature = "ui")]
impl VoxelFrameworkPlugin for UiPlugin {}
#[cfg(feature = "ui")]
impl DefaultImplementationPlugin for UiPlugin {}

#[cfg(feature = "ui")]
impl VoxelFrameworkPlugin for VoxelHudPlugin {}
#[cfg(feature = "ui")]
impl DefaultImplementationPlugin for VoxelHudPlugin {}

#[cfg(feature = "ui")]
impl VoxelFrameworkPlugin for CrosshairPlugin {}
#[cfg(feature = "ui")]
impl DefaultImplementationPlugin for CrosshairPlugin {}

#[cfg(feature = "ui")]
impl<V: VoxelType> VoxelFrameworkPlugin for crate::ui::CrosshairTargetPlugin<V> {}
#[cfg(feature = "ui")]
impl<V: VoxelType> ConveniencePlugin for crate::ui::CrosshairTargetPlugin<V> {}

#[cfg(feature = "ui")]
impl VoxelFrameworkPlugin for LoadingScreenPlugin {}
#[cfg(feature = "ui")]
impl DefaultImplementationPlugin for LoadingScreenPlugin {}

#[cfg(all(feature = "items", feature = "ui"))]
impl VoxelFrameworkPlugin for HotbarUiPlugin {}
#[cfg(all(feature = "items", feature = "ui"))]
impl DefaultImplementationPlugin for HotbarUiPlugin {}

#[cfg(all(feature = "items", feature = "ui"))]
impl<I: ItemType> VoxelFrameworkPlugin for PickupNotificationPlugin<I> {}
#[cfg(all(feature = "items", feature = "ui"))]
impl<I: ItemType> DefaultImplementationPlugin for PickupNotificationPlugin<I> {}

#[cfg(feature = "ui")]
impl VoxelFrameworkPlugin for PauseMenuPlugin {}
#[cfg(feature = "ui")]
impl DefaultImplementationPlugin for PauseMenuPlugin {}

#[cfg(feature = "ui")]
impl VoxelFrameworkPlugin for DebugOverlayPlugin {}
#[cfg(feature = "ui")]
impl DefaultImplementationPlugin for DebugOverlayPlugin {}

impl VoxelFrameworkPlugin for DayCyclePlugin {}
impl DefaultImplementationPlugin for DayCyclePlugin {}

impl VoxelFrameworkPlugin for SceneLightingPlugin {}
impl DefaultImplementationPlugin for SceneLightingPlugin {}

impl VoxelFrameworkPlugin for HeadlampPlugin {}
impl DefaultImplementationPlugin for HeadlampPlugin {}

impl VoxelFrameworkPlugin for PlacedLightsPlugin {}
impl DefaultImplementationPlugin for PlacedLightsPlugin {}

impl VoxelFrameworkPlugin for SettingsPlugin {}
impl DefaultImplementationPlugin for SettingsPlugin {}

impl<V: VoxelType> VoxelFrameworkPlugin for crate::VoxelCorePlugin<V> {}
impl<V: VoxelType> ConveniencePlugin for crate::VoxelCorePlugin<V> {}

impl<V: VoxelType> VoxelFrameworkPlugin for crate::VoxelPlugin<V> {}
impl<V: VoxelType> ConveniencePlugin for crate::VoxelPlugin<V> {}

impl VoxelFrameworkPlugin for crate::headless::HeadlessAssetsPlugin {}
impl ConveniencePlugin for crate::headless::HeadlessAssetsPlugin {}

impl VoxelFrameworkPlugin for crate::headless::GenerationOffPlugin {}
impl ConveniencePlugin for crate::headless::GenerationOffPlugin {}

#[cfg(feature = "automation")]
impl VoxelFrameworkPlugin for crate::automation::AutomationPlugin {}
#[cfg(feature = "automation")]
impl ConveniencePlugin for crate::automation::AutomationPlugin {}

#[cfg(feature = "items")]
impl<V: VoxelType, I: ItemType> VoxelFrameworkPlugin for MiningInputPlugin<V, I> {}
#[cfg(feature = "items")]
impl<V: VoxelType, I: ItemType> ConveniencePlugin for MiningInputPlugin<V, I> {}

#[cfg(feature = "items")]
impl<V: VoxelType, I: ItemType> VoxelFrameworkPlugin for PlacementInputPlugin<V, I> {}
#[cfg(feature = "items")]
impl<V: VoxelType, I: ItemType> ConveniencePlugin for PlacementInputPlugin<V, I> {}

#[cfg(all(feature = "crafting", feature = "ui"))]
impl<I: ItemType> VoxelFrameworkPlugin for CraftingUiPlugin<I> {}
#[cfg(all(feature = "crafting", feature = "ui"))]
impl<I: ItemType> ConveniencePlugin for CraftingUiPlugin<I> {}

#[cfg(all(feature = "items", feature = "ui"))]
impl<I: ItemType> VoxelFrameworkPlugin for HotbarContentPlugin<I> {}
#[cfg(all(feature = "items", feature = "ui"))]
impl<I: ItemType> DefaultImplementationPlugin for HotbarContentPlugin<I> {}
