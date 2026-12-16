//! Convenient re-exports of the game-facing API.
//!
//! Add `use voxel_framework::prelude::*;` to a game crate to pull in the
//! plugins, the main resources, components, messages, system sets and traits,
//! and the free functions a game calls itself (mining, placement, raycast,
//! voxel access, stats, effects, HUD values, spawning).
//!
//! Implementation helpers, systems that only their plugin registers, and
//! low-level algorithms (noise, mesh generation, chunk files, collision
//! primitives, occlusion) are not here: import them from their module, for
//! example `voxel_framework::noise::fbm` or `voxel_framework::skybox::sky_brightness`.

// Voxel types
#[allow(deprecated)]
pub use crate::voxel::DefaultTerrainVoxel;
pub use crate::voxel::{
    DefaultVoxel, MovementModifier, TerrainMaterialId, VoxelPalette, VoxelType,
};

// Author-defined content
pub use crate::content::{
    BlockContentSnapshot, BlockDefinition, BlockEngineProperties, BlockRegistry, ContentId,
    ContentRegistryError, ContentValue, VoxelContentPlugin,
};
#[cfg(feature = "items")]
pub use crate::content::{
    BlockDropContentPlugin, BlockDropContentSnapshot, BlockDropDefinition, BlockDropRegistry,
    BlockDropRegistryError, DropCount, ItemContentPlugin, ItemContentSnapshot, ItemDefinition,
    ItemRegistry, ItemRegistryError,
};

// Author-defined stats
pub use crate::stats::{
    StatChanged, StatCrossing, StatDefinition, StatDefinitionSnapshot, StatDirection, StatError,
    StatId, StatMark, StatRegistry, StatSet, StatValueSnapshot, VoxelStatsPlugin, add_stat,
    drain_stat, fill_stat, set_stat,
};

// Author-defined effects
pub use crate::effects::{
    ActiveEffectSet, EffectApplied, EffectDefinition, EffectDefinitionSnapshot, EffectError,
    EffectExpired, EffectId, EffectInstance, EffectInstanceSnapshot, EffectRegistry,
    VoxelEffectsPlugin, apply_effect, apply_effect_instance, tick_effects,
};

// Crafting
#[cfg(feature = "crafting")]
pub use crate::crafting::{
    CraftingError, CraftingIngredient, CraftingPlugin, CraftingRecipe, CraftingRegistry, can_craft,
    try_craft,
};
#[cfg(all(feature = "crafting", feature = "ui"))]
pub use crate::crafting::{CraftingMenuState, CraftingUiPlugin};

// Chunk types and constants
pub use crate::chunk::{
    CHUNK_SIZE, CHUNK_VOLUME, Chunk, ChunkCoord, ChunkCoordComp, ChunkLod, VOXEL_SIZE,
    chunk_center, chunk_origin, world_to_chunk_coord, world_to_local_coord,
};

// Mesh generation
pub use crate::mesh::{ChunkMeshBudget, MeshConfig, MeshSystems, PendingChunkMeshes};

// Generator
pub use crate::generator::terrain::{TerrainConfig, TerrainGenerator};
pub use crate::generator::{
    ChunkGenerator, GeneratorPlugin, GeneratorResource, MultiGenerator, MultiGeneratorPlugin,
    RegionGenerator,
};

// Headless composition
pub use crate::headless::{GenerationOffPlugin, HeadlessAssetsPlugin, HeadlessPlugins};

// Mesh plugin
pub use crate::mesh::MeshPlugin;

// World streaming
pub use crate::world::{
    ChunkLoadRequest, ChunkManager, ChunkModified, ChunkUnloadRequest, DEFAULT_LOAD_DISTANCE,
    DEFAULT_UNLOAD_DISTANCE, GameplayInputSystems, OcclusionPlugin, PersistenceConfig,
    PersistencePlugin, ViewerPosition, WorldClock, WorldClockPlugin, WorldClockSystems,
    WorldConfig, WorldPlugin, WorldStorage,
};

// World interaction API
pub use crate::world::{
    INTERACTION_REACH, RaycastHit, VoxelEdits, edit_voxel, edit_voxels, get_state_at, get_voxel_at,
    raycast, set_state_at, set_voxel_at,
};

// Chunk block-state helpers
pub use crate::chunk::face_to_state;

// Mining API
#[cfg(feature = "items")]
pub use crate::interaction::MiningInputPlugin;
pub use crate::interaction::{
    AreaMiningConfig, AreaMiningPlugin, MiningConfig, MiningPlugin, MiningProgress, MiningState,
    VoxelBroken, stop_mining, tick_mining,
};

// Mining overlay (optional Default Implementation plugin)
pub use crate::interaction::{
    MiningOverlay, MiningOverlayConfig, MiningOverlayPlugin, MiningOverlayStage,
    MiningOverlaySystems,
};

// Placement API
#[cfg(feature = "items")]
pub use crate::interaction::PlacementInputPlugin;
pub use crate::interaction::{
    PlacementConfig, PlacementPlugin, PlacementState, VoxelPlaced, tick_placement, try_place_voxel,
};

// Input bindings and the interaction camera
pub use crate::world::{
    ActionInput, InputAction, InputBinding, InputBindings, InteractionCamera, InteractionRay,
};

// Loading API
pub use crate::world::{LoadingPlugin, LoadingProgress, WorldLoadingState, WorldReady};

// Render
pub use crate::render::material::build_texture_array;
pub use crate::render::{
    ChunkMaterial, ChunkMaterialConfig, ChunkMaterialHandle, ChunkMaterialSection, ChunkRendered,
    ChunkTextureArray, RenderPlugin, TerrainMaterials,
};

// Fragment system
pub use crate::fragments::{Fragment, FragmentConfig, FragmentPlugin};

// Ambient particles
pub use crate::particles::{
    AmbientParticle, AmbientParticleAssets, AmbientParticleShape, AmbientParticleState,
    AmbientParticleSystems, AmbientParticlesConfig, AmbientParticlesPlugin,
};

// Audio SFX system
#[cfg(feature = "audio")]
pub use crate::audio::DefaultAudioPlugin;
pub use crate::audio::{PitchedSfxRequest, SfxConfig, SfxEvent, SfxFilter, SfxPlugin, SfxRequest};

// Test automation and inspection
pub use crate::automation::AutomationId;
#[cfg(feature = "automation")]
pub use crate::automation::{
    AutomationCondition, AutomationConfig, AutomationPlugin, AutomationScript,
    AutomationScriptError, AutomationStep, DEFAULT_REMOTE_PORT, KeyAction, MouseButtonName,
    UiTarget,
};

// Skybox
pub use crate::skybox::{
    SkyFigure, SkyFollowViewer, SkyLayer, SkyOrientation, SkyPlacement, SkyRange, SkyRegion,
    SkyShape, SkyTwinkle, StaticSkyConfig,
};
pub use crate::skybox::{SkyboxConfig, SkyboxMode, SkyboxPlugin, StarfieldConfig};

// Lighting
pub use crate::lighting::{
    AmbientConfig, DayCycleConfig, DayCyclePlugin, FillLightConfig, Headlamp, HeadlampLight,
    HeadlampPlugin, LightingSystems, PlacedLight, PlacedLightBudget, PlacedLightSource,
    PlacedLights, PlacedLightsPlugin, SceneFillLight, SceneLightingConfig, SceneLightingPlugin,
    SceneSunLight, SunConfig, SunLight, placed_light_voxel,
};

// Items system
#[cfg(feature = "items")]
pub use crate::items::inventory::{
    Container, ContainerComponent, ContainerExchangeError, InventorySlotError, PlayerInventory,
};
#[cfg(feature = "items")]
pub use crate::items::{
    DROP_LIFETIME_SECS, DROP_SPAWN_VELOCITY, DeathDropsConfig, DeathDropsPlugin, DefaultItem,
    DropLifetime, DropVisual, DropVisualConfig, DropVisualPlugin, DroppedItem, DropsPlugin,
    HOTBAR_SLOTS, HotbarLayout, HotbarLayoutPlugin, HotbarPlugin, HotbarSelectionChanged,
    HotbarState, Inventory, InventorySlot, ItemCollector, ItemPickedUp, ItemType, MagnetConfig,
    spawn_dropped_item,
};

// UI system
#[cfg(feature = "ui")]
pub use crate::ui::hud::{
    HudAnchor, HudBar, HudBindingKind, HudConditionalStyle, HudDefinitionError, HudDiagnostic,
    HudDiagnosticKind, HudElementDefinition, HudElementId, HudElementSnapshot, HudIcon,
    HudIconSource, HudPlacement, HudPresentation, HudRegistry, HudRegistryError, HudScalar,
    HudScalarField, HudSegments, HudStackDirection, HudStyleCondition, HudStyleOverride,
    HudSystemSet, HudText, HudTheme, HudValue, HudValueChanged, HudValueError, HudValueId,
    HudValueKind, HudValueSet, HudValueSnapshot, MAX_HUD_SEGMENTS, VoxelHudPlugin,
    remove_hud_value, set_hud_value,
};
#[cfg(feature = "ui")]
pub use crate::ui::{
    ButtonColors, ButtonOutline, CrosshairConfig, CrosshairPlugin, DebugOverlayPlugin,
    DebugOverlayState, LoadingScreenConfig, LoadingScreenLayout, LoadingScreenPlugin,
    LoadingScreenTheme, PauseMenuButtonOutlines, PauseMenuConfig, PauseMenuPlugin, PauseMenuState,
    PauseMenuTheme, ShadowedText, UiFonts, UiPlugin, UiTextShadow,
};
#[cfg(feature = "ui")]
pub use crate::ui::{
    CrosshairReach, CrosshairShape, CrosshairStyle, CrosshairStyles, CrosshairSystems,
    CrosshairTarget, CrosshairTargetPlugin,
};
#[cfg(all(feature = "items", feature = "ui"))]
pub use crate::ui::{
    HotbarContentPlugin, HotbarPickupPulse, HotbarPlacement, HotbarSlotStyle, HotbarUiConfig,
    HotbarUiPlugin, ItemIconPalette, PickupNotificationAccentBar, PickupNotificationConfig,
    PickupNotificationFilter, PickupNotificationLabel, PickupNotificationLayout,
    PickupNotificationPlugin, PickupNotificationSeen, ShowPickupNotification,
};
#[cfg(feature = "ui")]
pub use crate::ui::{
    HudMode, RegisterVisorSettingExt, VisorHudConfig, VisorHudParam, VisorHudZone,
};

// Player (grounded / free flight)
pub use crate::player::camera_response::{
    CameraResponse, CameraResponseConfig, camera_response_apply, camera_response_restore,
};
pub use crate::player::{
    DEFAULT_MAX_HEALTH, PLAYER_HALF_HEIGHT, PLAYER_RADIUS, Player, PlayerConfig, PlayerCrouching,
    PlayerDamaged, PlayerDied, PlayerImpact, PlayerMode, PlayerModifiers, PlayerMovementConfig,
    PlayerPlugin, PlayerRespawnSystems, PlayerRespawned, PlayerSpawnPoint, PlayerSystems, RollMode,
    SPRINT_MULTIPLIER, SnapRollEasing, player_cursor_system, player_input_active, player_look,
    player_move, player_resolve_collision, player_sync_viewer, spawn_player,
};

// Mobs
#[cfg(feature = "mobs")]
pub use crate::mobs::{
    DespawnOutsideWindow, MOB_HALF_HEIGHT, MOB_RADIUS, Mob, MobAiState, MobConfig, MobDied,
    MobKind, MobPlugin, MobRegistry, MobRegistryError, MobSpawnRules, MobSpawnerPlugin,
    SpawnContext, SpawnPlacement, SpawnRing, SpawnRule, SpawnZone, TimeWindow, spawn_mob,
    spawn_mob_kind,
};

// World manifest (`world.json`)
pub use crate::world::manifest::{WorldManifest, WorldManifestPlugin};

// Settings persistence
pub use crate::settings::{
    CustomSettings, PersistedSettings, RegisterSettingExt, SaveSettingsRequest, SettingChanged,
    SettingDef, SettingKind, SettingValue, SettingsPlugin, SettingsSystems,
};

// Pause
pub use crate::pause::{PausePlugin, PauseState, gameplay_running};

// Plugin catalog category marker traits
pub use crate::plugin_category::{
    ConveniencePlugin, DefaultImplementationPlugin, EnginePlugin, GameplayPlugin,
    VoxelFrameworkPlugin, WorldDataPlugin,
};

// Top-level plugins
pub use crate::{VoxelCorePlugin, VoxelPlugin};
