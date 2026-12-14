//! Convenient re-exports of the most commonly used types.
//!
//! Add `use voxel_framework::prelude::*;` to a game crate to pull in all
//! public framework types without needing individual imports.

// Voxel types
pub use crate::voxel::{
    DefaultTerrainVoxel, DefaultVoxel, MovementModifier, TerrainMaterialId, VoxelPalette, VoxelType,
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
    CraftingError, CraftingIngredient, CraftingMenuState, CraftingPlugin, CraftingRecipe,
    CraftingRegistry, CraftingUiPlugin, can_craft, try_craft,
};

// Chunk types and constants
pub use crate::chunk::{
    CHUNK_SIZE, CHUNK_VOLUME, Chunk, ChunkCoord, ChunkCoordComp, ChunkLod, VOXEL_SIZE,
    chunk_center, chunk_origin,
    persistence::{chunk_filename, load_chunk, save_chunk},
    world_to_chunk_coord, world_to_local_coord,
};

// Noise
pub use crate::noise::{fbm, hash3, value_noise};

// Mesh generation
pub use crate::mesh::{
    ATTRIBUTE_FACE_EXPOSED, ATTRIBUTE_TEXTURE_LAYER, ChunkMeshBudget, ChunkNeighbors, MeshConfig,
    MeshSystems, PendingChunkMeshes, generate_chunk_material_meshes,
    generate_chunk_material_meshes_with_config, generate_chunk_mesh,
    generate_chunk_mesh_with_neighbors,
};

// Generator
pub use crate::generator::asteroid::{
    AsteroidClass, AsteroidMaterials, AsteroidMineral, DEFAULT_MINERAL_NOISE_FREQUENCY,
    MineralPlacement,
};
pub use crate::generator::asteroid::{AsteroidConfig, AsteroidGenerator, MineralFrequencies};
pub use crate::generator::terrain::{TerrainConfig, TerrainGenerator};
pub use crate::generator::{
    ChunkGenerator, ChunkTask, GeneratorPlugin, GeneratorResource, MultiGenerator,
    MultiGeneratorPlugin, RegionGenerator,
};

// Headless composition
pub use crate::headless::{GenerationOffPlugin, HeadlessAssetsPlugin, HeadlessPlugins};

// Mesh plugin
pub use crate::mesh::MeshPlugin;

// World streaming
pub use crate::world::{
    ChunkLoadRequest, ChunkManager, ChunkModified, ChunkUnloadRequest, DEFAULT_LOAD_DISTANCE,
    DEFAULT_UNLOAD_DISTANCE, DayCycleConfig, DayCyclePlugin, GameplayInputSystems, OcclusionPlugin,
    PersistenceConfig, PersistencePlugin, SunLight, ViewerPosition, WorldConfig, WorldPlugin,
    is_chunk_occluded,
};

// World interaction API
pub use crate::world::{
    INTERACTION_REACH, RaycastHit, capsule_overlaps_voxels, get_state_at, get_voxel_at, raycast,
    record_voxel_edit, resolve_capsule_collision, resolve_sphere_collision, set_state_at,
    set_voxel_at, sphere_overlaps_voxels,
};

// Chunk block-state helpers
pub use crate::chunk::face_to_state;

// Mining API
#[cfg(feature = "items")]
pub use crate::world::MiningInputPlugin;
pub use crate::world::{
    MiningConfig, MiningPlugin, MiningProgress, MiningState, VoxelBroken, mining_input_system,
    stop_mining, tick_mining,
};

// Mining overlay (optional Default Implementation plugin)
pub use crate::world::{
    MiningOverlay, MiningOverlayConfig, MiningOverlayPlugin, MiningOverlayStage,
    MiningOverlaySystems, mining_overlay_stage, mining_overlay_transform, update_mining_overlay,
};

// Placement API
pub use crate::world::{
    PlacementConfig, PlacementPlugin, PlacementState, VoxelPlaced, tick_placement, try_place_voxel,
};
#[cfg(feature = "items")]
pub use crate::world::{PlacementInputPlugin, placement_input_system};

// Loading API
pub use crate::world::{LoadingPlugin, LoadingProgress, WorldLoadingState, WorldReady};

// Render
pub use crate::render::material::{build_texture_array, chunk_aabb};
pub use crate::render::{
    ChunkMaterial, ChunkMaterialConfig, ChunkMaterialHandle, ChunkMaterialSection, ChunkRendered,
    ChunkTextureArray, RenderPlugin, TerrainMaterials,
};

// Fragment system
pub use crate::fragments::{Fragment, FragmentConfig, FragmentPlugin};

// Ambient particles
pub use crate::particles::{
    AmbientParticle, AmbientParticleAssets, AmbientParticleShape, AmbientParticleState,
    AmbientParticleSystems, AmbientParticlesConfig, AmbientParticlesPlugin, ambient_particle_size,
    ambient_particle_state,
};

// Audio SFX system
pub use crate::audio::{
    DefaultAudioPlugin, PitchedSfxRequest, SfxConfig, SfxEvent, SfxFilter, SfxPlugin, SfxRequest,
};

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
    SkyShape, SkyTwinkle, StaticSkyConfig, generate_sky_layer, generate_sky_layout,
    pick_weighted_index, sky_brightness, sky_diamond_mesh, sky_twinkle_timing,
};
pub use crate::skybox::{SkyboxConfig, SkyboxMode, SkyboxPlugin, StarfieldConfig};

// Lighting
pub use crate::lighting::{
    AmbientConfig, FillLightConfig, Headlamp, HeadlampLight, HeadlampPlugin, LightingSystems,
    PlacedLight, PlacedLightBudget, PlacedLightSource, PlacedLights, PlacedLightsPlugin,
    SceneFillLight, SceneLightingConfig, SceneLightingPlugin, SceneSunLight, SunConfig,
    light_rotation, placed_light_chunk, placed_light_voxel, select_active_lights,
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
    HotbarState, Inventory, InventorySlot, ItemCollector, ItemPickedUp, ItemType,
    LoadedPlayerInventory, MagnetConfig, load_inventory, load_player_inventory, save_inventory,
    save_player_inventory, spawn_dropped_item,
};

// UI system
pub use crate::ui::hud::{
    HudAnchor, HudBar, HudBindingKind, HudConditionalStyle, HudDefinitionError, HudDiagnostic,
    HudDiagnosticKind, HudElementDefinition, HudElementId, HudElementSnapshot, HudIcon,
    HudIconSource, HudPlacement, HudPresentation, HudRegistry, HudRegistryError, HudScalar,
    HudScalarField, HudSegments, HudStackDirection, HudStyleCondition, HudStyleOverride,
    HudSystemSet, HudText, HudTheme, HudValue, HudValueChanged, HudValueError, HudValueId,
    HudValueKind, HudValueSet, HudValueSnapshot, MAX_HUD_SEGMENTS, VoxelHudPlugin,
    remove_hud_value, set_hud_value,
};
pub use crate::ui::{
    ButtonColors, ButtonOutline, CrosshairConfig, CrosshairPlugin, DebugOverlayPlugin,
    DebugOverlayState, LoadingScreenConfig, LoadingScreenLayout, LoadingScreenPlugin,
    LoadingScreenTheme, PauseMenuButtonOutlines, PauseMenuConfig, PauseMenuPlugin, PauseMenuState,
    PauseMenuTheme, SaveSettingsRequest, ShadowedText, UiFonts, UiPlugin, UiTextShadow,
};
pub use crate::ui::{
    CrosshairReach, CrosshairShape, CrosshairStyle, CrosshairStyles, CrosshairSystems,
    CrosshairTarget, CrosshairTargetPlugin, crosshair_target_system,
};
#[cfg(feature = "items")]
pub use crate::ui::{
    HotbarContentPlugin, HotbarPickupPulse, HotbarSlotStyle, HotbarUiConfig, HotbarUiPlugin,
    ItemIconPalette, PickupNotificationAccentBar, PickupNotificationConfig,
    PickupNotificationFilter, PickupNotificationLabel, PickupNotificationLayout,
    PickupNotificationPlugin, PickupNotificationSeen, ShowPickupNotification,
};

// Player (6DOF jetpack / grounded)
pub use crate::player::camera_response::{
    CameraResponse, CameraResponseConfig, camera_response_apply, camera_response_restore,
};
pub use crate::player::persistence::{load_spawn_position, save_spawn_position};
pub use crate::player::{
    DEFAULT_MAX_HEALTH, PLAYER_HALF_HEIGHT, PLAYER_RADIUS, Player, PlayerConfig, PlayerCrouching,
    PlayerDamaged, PlayerDied, PlayerImpact, PlayerMode, PlayerModifiers, PlayerMovementConfig,
    PlayerPlugin, PlayerRespawnSystems, PlayerRespawned, PlayerSpawnPoint, PlayerSystems, RollMode,
    SPRINT_MULTIPLIER, SnapRollEasing, default_health_stat, health_system, player_chunks_loaded,
    player_cursor_system, player_input_active, player_look, player_move, player_resolve_collision,
    player_rest_while_paused, player_sync_viewer, respawn_system, spawn_player,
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
    CustomSettings, PersistedSettings, RENDER_DISTANCE_STEP, RENDER_DISTANCE_UNLOAD_MARGIN,
    RegisterSettingExt, SettingChanged, SettingDef, SettingKind, SettingValue, SettingsFile,
    SettingsPlugin, SettingsSystems, load_settings_system, save_settings_system,
};

// Plugin catalog category marker traits
pub use crate::plugin_category::{
    ConveniencePlugin, DefaultImplementationPlugin, EnginePlugin, GameplayPlugin,
    VoxelFrameworkPlugin, WorldDataPlugin,
};

// Top-level plugins
pub use crate::{VoxelCorePlugin, VoxelPlugin};
