//! Survival-style terrain example — grounded terrain world with gravity, jump, mining.
//!
//! Controls:
//!   WASD — walk  |  Space — jump  |  Mouse — look
//!   Shift — sprint  |  Ctrl — crouch
//!   Left click — mine block  |  Right click — place block from hotbar
//!   Scroll wheel — switch hotbar slot
//!   E — inventory  |  C — crafting menu
//!   Escape — pause menu  |  F3 — debug overlay
//!
//! Debug effects (for demo/testing):
//!   F5 — Speed effect  |  F6 — Regeneration effect
//!   F7 — Poison effect  |  F8 — Jump Boost effect
//!   P — Haste effect
//!
//! The log reports every damage the player takes and every respawn, with the
//! health left and the places of death and respawn.
//!
//! Built with `--features automation`, the example also accepts two flags of
//! its own (the framework never reads the command line):
//!   --automation <script.json>   run the steps in the file, then exit
//!   --automation-remote <port>   serve the remote endpoint on 127.0.0.1

use bevy::asset::RenderAssetUsages;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use std::sync::Arc;
use voxel_framework::audio::{DefaultAudioPlugin, SfxConfig, SfxEvent};
use voxel_framework::items::inventory::PlayerInventory;
use voxel_framework::items::{DefaultItem, ItemCollector};
use voxel_framework::prelude::*;

// ─── Status effects ──────────────────────────────────────────────────────────
//
// The framework gives no meaning to effects. This example defines its own in
// the `EffectRegistry`, keeps the active ones in an `ActiveEffectSet`
// resource, and `apply_effects` turns them into `PlayerModifiers` and into
// regeneration and poison on the health stat. The level of an active effect
// is its stack count.
//
// Attributes, per level: `speed`, `jump` and `mining_speed` multiply by
// `1 + a * level` when positive and divide by `1 + |a| * level` when
// negative; `resistance` removes `a * level` of the damage taken;
// `regen_per_sec` heals and `poison_per_sec` hurts (never below 1 point).

/// Registers the example's effects.
fn register_effects(mut effects: ResMut<EffectRegistry>) {
    let effect = |id: &str, name: &str, color: [f32; 4]| {
        EffectDefinition::new(id)
            .named(name)
            .max_stacks(3)
            .attribute("color", ContentValue::Color(color))
    };
    for definition in [
        effect("speed", "Speed", [0.4, 0.8, 1.0, 1.0]).attribute("speed", 0.2),
        effect("slowness", "Slowness", [0.5, 0.5, 0.7, 1.0]).attribute("speed", -0.15),
        effect("jump_boost", "Jump Boost", [0.5, 1.0, 0.5, 1.0]).attribute("jump", 0.2),
        effect("haste", "Haste", [0.9, 0.7, 0.2, 1.0]).attribute("mining_speed", 0.2),
        effect("mining_fatigue", "Mining Fatigue", [0.3, 0.2, 0.5, 1.0])
            .attribute("mining_speed", -0.3),
        effect("regeneration", "Regeneration", [0.6, 1.0, 0.6, 1.0])
            .attribute("regen_per_sec", 1.0),
        effect("poison", "Poison", [0.4, 0.6, 0.1, 1.0]).attribute("poison_per_sec", 1.0),
        effect("resistance", "Resistance", [0.6, 0.4, 0.8, 1.0]).attribute("resistance", 0.2),
    ] {
        effects.insert_or_replace(definition);
    }
}

/// `1 + a * level` for a positive `a`, `1 / (1 + |a| * level)` for a negative one.
fn level_multiplier(a: f32, level: f32) -> f32 {
    if a >= 0.0 {
        1.0 + a * level
    } else {
        1.0 / (1.0 + a.abs() * level)
    }
}

/// Ticks the active effects, writes `PlayerModifiers` from them, and applies
/// regeneration and poison to the player's health stat.
fn apply_effects(
    time: Res<Time>,
    registry: Res<EffectRegistry>,
    mut active: ResMut<ActiveEffectSet>,
    mut modifiers: ResMut<PlayerModifiers>,
    config: Res<PlayerConfig>,
    stats: Res<StatRegistry>,
    mut players: Query<&mut StatSet, With<Player>>,
    mut changed: MessageWriter<StatChanged>,
) {
    let dt = time.delta_secs();
    active.tick(dt);

    let mut next = PlayerModifiers::default();
    let mut health_per_sec = 0.0;
    let mut poison_per_sec = 0.0;
    for instance in active.iter() {
        let Some(definition) = registry.get(instance.id().as_str()) else {
            continue;
        };
        let level = instance.stacks() as f32;
        let attr = |key: &str| definition.number_attribute(key).unwrap_or(0.0) as f32;
        next.speed *= level_multiplier(attr("speed"), level);
        next.jump *= level_multiplier(attr("jump"), level);
        next.mining_speed *= level_multiplier(attr("mining_speed"), level);
        next.damage_taken *= 1.0 - (attr("resistance") * level).clamp(0.0, 1.0);
        health_per_sec += attr("regen_per_sec") * level;
        poison_per_sec += attr("poison_per_sec") * level;
    }
    *modifiers = next;

    let Ok(mut values) = players.single_mut() else {
        return;
    };
    let id = config.health_stat.as_str();
    let Ok(health) = values.get(id, &stats) else {
        return;
    };
    // Poison never takes the last point; regeneration is not limited by it.
    let poison = (poison_per_sec * dt).min((health - 1.0).max(0.0));
    let delta = health_per_sec * dt - poison;
    if delta != 0.0 {
        let _ = add_stat(id, delta, &stats, &mut values, &mut changed);
    }
}

/// Handles to the voxel textures pending assembly into a texture array.
///
/// Layers (match `DefaultTerrainVoxel::texture_layer`):
///   0 — Air placeholder (grey)
///   1 — Grass  → grass_top.png
///   2 — Dirt   → dirt.png
///   3 — Stone  → stone.png
///   4 — Sand   → sand.png
///   5 — Wood   → wood_log.png
///   6 — Leaves → leaves.png
///   7 — Gravel → gravel.png
///   8 — Snow   → snow.png
///   9 — Water  → water.png
#[derive(Resource)]
struct PendingTextures {
    handles: Vec<Handle<Image>>,
    assembled: bool,
}

// ─── Block-info overlay ──────────────────────────────────────────────────────

/// Cached result of the per-frame "looked-at" raycast.
#[derive(Resource, Default)]
struct LookedAtBlock {
    /// Voxel the camera crosshair is pointing at, or `None` if the ray missed.
    voxel: Option<(DefaultTerrainVoxel, IVec3)>, // (type, world grid position)
}

/// Marker component for the block-info HUD text node.
#[derive(Component)]
struct BlockInfoText;

/// Spawns the block-info HUD text in the top right corner. It is hidden while
/// a menu is open (see `hide_block_info_in_menus`).
fn spawn_block_info_ui(mut commands: Commands) {
    commands.spawn((
        BlockInfoText,
        Text::new(""),
        TextFont {
            font_size: 14.0,
            ..default()
        },
        TextColor(Color::WHITE),
        Node {
            position_type: PositionType::Absolute,
            top: Val::Px(8.0),
            // Placed to the right so it doesn't overlap the F3 overlay (left side).
            right: Val::Px(8.0),
            ..default()
        },
        BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.55)),
        ZIndex(199),
    ));
}

/// Hides the block-info text while the pause menu or the settings screen is
/// open, as the framework does with its crosshair: a HUD of the game drawn
/// over a menu reads as part of the menu.
fn hide_block_info_in_menus(
    pause: Res<State<PauseState>>,
    mut text_q: Query<&mut Visibility, With<BlockInfoText>>,
) {
    let wanted = match pause.get() {
        PauseState::Playing => Visibility::Inherited,
        PauseState::Paused => Visibility::Hidden,
    };
    for mut visibility in &mut text_q {
        visibility.set_if_neq(wanted);
    }
}

/// Raycasts from the camera every frame and updates `LookedAtBlock` + the HUD.
/// Registers the shipped definitions of the terrain blocks and the items
/// (hardness, mining levels and tools) and the shipped terrain drops.
fn register_content(
    mut blocks: ResMut<BlockRegistry<DefaultTerrainVoxel>>,
    mut items: ResMut<ItemRegistry<DefaultItem>>,
    mut drops: ResMut<BlockDropRegistry<DefaultItem>>,
) {
    for definition in DefaultTerrainVoxel::block_definitions() {
        blocks.insert_or_replace(definition);
    }
    for definition in DefaultItem::item_definitions() {
        items.insert_or_replace(definition);
    }
    for (block_id, drop) in DefaultItem::terrain_block_drops() {
        drops.register_drop(block_id, drop);
    }
}

fn update_block_info(
    camera_q: Query<&GlobalTransform, With<InteractionCamera>>,
    manager: Res<ChunkManager>,
    blocks: Res<BlockRegistry<DefaultTerrainVoxel>>,
    chunks: Query<&Chunk<DefaultTerrainVoxel>>,
    mut looked_at: ResMut<LookedAtBlock>,
    mut text_q: Query<&mut Text, With<BlockInfoText>>,
) {
    let Ok(cam_tf) = camera_q.single() else {
        return;
    };
    let origin = cam_tf.translation();
    let direction = cam_tf.forward().as_vec3();

    let hit = raycast(origin, direction, 8.0, &manager, &chunks);

    looked_at.voxel = hit.as_ref().and_then(|h| {
        let entity = manager.get_entity(h.chunk_coord)?;
        let chunk = chunks.get(entity).ok()?;
        let (x, y, z) = h.local;
        let v = chunk.get(x, y, z);
        // World-grid position of the hit voxel
        let world_grid =
            h.chunk_coord * CHUNK_SIZE as i32 + IVec3::new(x as i32, y as i32, z as i32);
        Some((v, world_grid))
    });

    let Ok(mut text) = text_q.single_mut() else {
        return;
    };

    *text = match &looked_at.voxel {
        Some((v, pos)) => Text::new(format!(
            "Looking at: {} (hardness: {:.1}, lvl: {})\nPos: ({}, {}, {})",
            v.name(),
            blocks.hardness_of(*v),
            blocks.mining_level_of(*v),
            pos.x,
            pos.y,
            pos.z,
        )),
        None => Text::new("Looking at: nothing"),
    };
}

/// Reads `--world <name>` from CLI args.  Falls back to `default_name`.
///
/// Load order:
/// 1. `worlds/<name>/world.json` — if the world has been run before, load from
///    the manifest written by [`WorldManifestPlugin`], which restores the
///    whole configuration the world was created with.
/// 2. `examples/<name>.toml` — template config for the first run.
/// 3. [`WorldConfig::default`] with `world_name` set — if neither file exists.
fn load_world_config(default_name: &str) -> WorldConfig {
    let args: Vec<String> = std::env::args().collect();
    let name = args
        .windows(2)
        .find(|w| w[0] == "--world")
        .map(|w| w[1].clone())
        .unwrap_or_else(|| default_name.to_string());

    // Try the persisted world manifest first.
    let storage = WorldStorage::new("worlds", name.as_str());
    if storage
        .world_dir()
        .is_some_and(|dir| dir.join("world.json").exists())
    {
        return WorldConfig::from_storage(&storage);
    }

    // Fall back to the TOML template for the first run.
    let toml_path = format!("examples/{}.toml", name);
    WorldConfig::from_file(&toml_path)
        .inspect_err(|e| eprintln!("Could not load '{toml_path}': {e}. Using the defaults."))
        .unwrap_or_else(|_| WorldConfig {
            world_name: name,
            ..WorldConfig::default()
        })
}

/// Value that follows `flag` on the command line, if the flag is present.
fn flag_value(flag: &str) -> Option<String> {
    let args: Vec<String> = std::env::args().collect();
    args.windows(2).find(|w| w[0] == flag).map(|w| w[1].clone())
}

/// Builds the automation plugin from this example's own `--automation` and
/// `--automation-remote` flags. Without either flag the plugin is disabled and
/// adds nothing to the app.
#[cfg(feature = "automation")]
fn automation_plugin() -> AutomationPlugin {
    let script = flag_value("--automation");
    let remote = flag_value("--automation-remote");
    if script.is_none() && remote.is_none() {
        return AutomationPlugin::disabled();
    }

    let mut config = AutomationConfig::default();
    if let Some(path) = script {
        config = config.with_script_file(&path).unwrap_or_else(|error| {
            eprintln!("{error}");
            std::process::exit(2);
        });
    }
    if let Some(port) = remote {
        let port = port.parse().unwrap_or_else(|_| {
            eprintln!("--automation-remote needs a port number, got '{port}'");
            std::process::exit(2);
        });
        config = config.with_remote(port);
    }
    AutomationPlugin::enabled(config)
}

/// Returns the app's exit status so a failed automation script ends the
/// process with a non-zero code.
fn main() -> AppExit {
    #[cfg(not(feature = "automation"))]
    if flag_value("--automation").is_some() || flag_value("--automation-remote").is_some() {
        eprintln!("automation flags need the example built with `--features automation`");
        std::process::exit(2);
    }

    let world_config = load_world_config("survival_terrain");

    let player_config = PlayerConfig {
        spawn_position: Vec3::new(8.0, 60.0, 8.0),
        speed: 6.0,
        mode: PlayerMode::Grounded {
            gravity: 20.0,
            jump_speed: 8.0,
        },
        ..default()
    };

    let sfx_config = SfxConfig::new();

    let mut app = App::new();
    app.add_plugins(DefaultPlugins)
        // ── Engine (terrain voxel type) ──────────────────────────────────────
        .add_plugins(VoxelPlugin::<DefaultTerrainVoxel>::new())
        .add_plugins(GeneratorPlugin::<DefaultTerrainVoxel>::new())
        .add_plugins(PersistencePlugin::<DefaultTerrainVoxel>::new())
        // ── Storage: every saved file goes to `worlds/<name>/` ───────────────
        .insert_resource(WorldStorage::new(
            "worlds",
            world_config.world_name.as_str(),
        ))
        // ── Player (grounded with gravity) ───────────────────────────────────
        .add_plugins(PlayerPlugin::<DefaultTerrainVoxel>::new())
        // ── Saved settings: applied at startup, written on leaving Settings ──
        .add_plugins(SettingsPlugin)
        // ── Content: hardness, mining levels and tools come from these ───────
        .add_plugins(VoxelContentPlugin::<DefaultTerrainVoxel>::new())
        .add_plugins(ItemContentPlugin::<DefaultItem>::new())
        // ── Mining & placement input (batteries-included) ────────────────────
        .add_plugins(MiningInputPlugin::<DefaultTerrainVoxel, DefaultItem>::new())
        .add_plugins(DropsPlugin::<DefaultTerrainVoxel, DefaultItem>::new())
        // Draws each drop as a small cube in the item's color.
        .add_plugins(DropVisualPlugin::<DefaultItem>::new())
        // Right click places the block item in the selected hotbar slot and
        // uses one up; `DefaultItem::item_definitions()` says which voxel
        // each block item places.
        .add_plugins(PlacementInputPlugin::<DefaultTerrainVoxel, DefaultItem>::new())
        // ── Crafting (C to open) ─────────────────────────────────────────────
        .add_plugins(CraftingPlugin::<DefaultItem>::new())
        .add_plugins(CraftingUiPlugin::<DefaultItem>::new())
        // ── Day/night cycle (manages sun + sky color) ────────────────────────
        .add_plugins(DayCyclePlugin)
        // ── Pickup notifications for the example's item type ─────────────────
        .add_plugins(PickupNotificationPlugin::<DefaultItem>::new())
        // ── Debug overlay (F3 toggle) ────────────────────────────────────────
        .add_plugins(DebugOverlayPlugin)
        // ── Mobs (patrol + chase + attack), spawned by day/night rules ──────
        .add_plugins(MobPlugin::<DefaultTerrainVoxel>::new())
        .add_plugins(MobSpawnerPlugin::<DefaultTerrainVoxel>::new())
        // ── Audio (real bevy_audio playback) ────────────────────────────────
        .add_plugins(DefaultAudioPlugin)
        // ── World manifest (writes world.json on first run) ──────────────────
        .add_plugins(WorldManifestPlugin)
        // ── Stats and effects: the health stat and the example's effects ─────
        .add_plugins(VoxelStatsPlugin)
        .add_plugins(VoxelEffectsPlugin)
        // ── Pause menu ───────────────────────────────────────────────────────
        .add_plugins(PauseMenuPlugin)
        // ── Resources ────────────────────────────────────────────────────────
        .insert_resource(sfx_config)
        .insert_resource(GeneratorResource::<DefaultTerrainVoxel> {
            generator: Arc::new(TerrainGenerator::new(TerrainConfig::default())),
        })
        .insert_resource(player_config)
        .insert_resource(WorldClock {
            day_length_secs: 300.0, // 5-minute days
            time_of_day: 0.35,      // start mid-morning — sun visible
        })
        .insert_resource(world_config)
        // ── Block-info overlay (looked-at block) ─────────────────────────────
        .init_resource::<LookedAtBlock>()
        .add_systems(
            Startup,
            (
                (register_content, setup_drops).chain(),
                register_effects,
                // The container must exist before it is seeded.
                (spawn_player_container, setup_crafting).chain(),
                setup_audio,
                setup_mobs,
                spawn_block_info_ui,
                setup_textures,
                spawn_inventory_ui,
                spawn_effects_hud,
            ),
        )
        .add_systems(
            Update,
            (
                update_block_info,
                assemble_texture_array,
                toggle_inventory_ui,
                update_inventory_ui,
                debug_apply_effects,
                apply_effects.before(PlayerSystems),
            )
                .run_if(in_state(PauseState::Playing)),
        )
        .add_systems(
            Update,
            (
                update_effects_hud,
                hide_block_info_in_menus.run_if(state_changed::<PauseState>),
                attach_item_collector,
                log_damage_and_respawn.after(PlayerSystems),
            ),
        );

    #[cfg(feature = "automation")]
    app.add_plugins(automation_plugin());

    app.run()
}

/// Logs every damage the player takes and every respawn.
///
/// It runs after `PlayerSystems`, so the health is read after the damage of
/// the frame was applied: a lethal damage logs the full health of the
/// respawned player.
fn log_damage_and_respawn(
    mut damaged: MessageReader<PlayerDamaged>,
    mut respawned: MessageReader<PlayerRespawned>,
    config: Res<PlayerConfig>,
    stats: Res<StatRegistry>,
    players: Query<&StatSet, With<Player>>,
) {
    let id = config.health_stat.as_str();
    let (health, max) = match (players.single(), stats.get(id)) {
        (Ok(values), Some(definition)) => (
            values.get(id, &stats).unwrap_or(0.0),
            definition.max_value(),
        ),
        _ => (0.0, 0.0),
    };
    for event in damaged.read() {
        info!(
            "player damaged: {:.1} (health {:.1}/{:.1})",
            event.amount, health, max
        );
    }
    for event in respawned.read() {
        info!(
            "player respawned: died at {:.1}, respawned at {:.1} (health {:.1}/{:.1})",
            event.died_at, event.respawn_at, health, max
        );
    }
}

/// Spawns the player inventory (9 hotbar slots and the equipment slot) so
/// the magnet, hotbar, and crafting systems can locate it via ECS queries.
fn spawn_player_container(mut commands: Commands) {
    commands.spawn(PlayerInventory::<DefaultItem>::new());
}

/// Marks the player as the entity that attracts and collects drops.
///
/// `ItemCollector` goes on the player, not on the container: the magnet
/// measures distances from the `Transform` of the collector, and a collector
/// without one collects nothing.
fn attach_item_collector(
    mut commands: Commands,
    players: Query<Entity, (With<Player>, Without<ItemCollector>)>,
) {
    for player in &players {
        commands.entity(player).insert(ItemCollector);
    }
}

/// Seeds the crafting registry with example recipes and the inventory with
/// starting materials so the player can try crafting immediately.
fn setup_crafting(
    mut registry: ResMut<CraftingRegistry<DefaultItem>>,
    mut container_query: Query<&mut PlayerInventory<DefaultItem>>,
) {
    // Sample recipes.
    registry.add(CraftingRecipe {
        name: "Crystal Shard",
        ingredients: vec![CraftingIngredient {
            item: DefaultItem::IronOre,
            count: 4,
        }],
        outputs: vec![CraftingIngredient {
            item: DefaultItem::Crystal,
            count: 1,
        }],
    });
    registry.add(CraftingRecipe {
        name: "Rare Mineral",
        ingredients: vec![
            CraftingIngredient {
                item: DefaultItem::IronOre,
                count: 2,
            },
            CraftingIngredient {
                item: DefaultItem::Crystal,
                count: 1,
            },
        ],
        outputs: vec![CraftingIngredient {
            item: DefaultItem::RareMineral,
            count: 1,
        }],
    });
    registry.add(CraftingRecipe {
        name: "Rock Fragments",
        ingredients: vec![CraftingIngredient {
            item: DefaultItem::RareMineral,
            count: 1,
        }],
        outputs: vec![CraftingIngredient {
            item: DefaultItem::RockFragment,
            count: 3,
        }],
    });

    // Seed starting tools, some dirt to build with and a small rock stash so
    // the player can mine, place and try crafting immediately.  Resources
    // like IronOre must be earned by mining.
    if let Ok(mut container) = container_query.single_mut() {
        container.add(DefaultItem::WoodenPickaxe, 1);
        container.add(DefaultItem::Dirt, 16);
        container.add(DefaultItem::StonePickaxe, 1);
        container.add(DefaultItem::RockFragment, 3);
    }
}

/// Gives some terrain blocks drops of their own, on top of the shipped
/// terrain drops of [`register_content`] (each block with an item of the same
/// kind drops one of it). Leaves and water drop nothing.
fn setup_drops(mut drops: ResMut<BlockDropRegistry<DefaultItem>>) {
    // A grass block drops dirt: there is no grass item.
    drops.replace_drops("grass", [BlockDropDefinition::fixed(DefaultItem::Dirt, 1)]);
    // Stone drops cobblestone (mining level 1, needs a pickaxe).
    drops.replace_drops(
        "stone",
        [BlockDropDefinition::fixed(DefaultItem::Cobblestone, 1)],
    );
    // Wood drops a log, not a wood block.
    drops.replace_drops("wood", [BlockDropDefinition::fixed(DefaultItem::Log, 1)]);
    // Snow drops one or two snowballs, not a snow block.
    drops.replace_drops(
        "snow",
        [BlockDropDefinition::new(
            DefaultItem::Snowball,
            DropCount::range(1, 2),
        )],
    );
    // Coal ore drops a coal lump.
    drops.replace_drops(
        "coal_ore",
        [BlockDropDefinition::fixed(DefaultItem::Coal, 1)],
    );
}

/// Registers sound effect asset paths.
///
/// Place `.ogg` files under `assets/survival_terrain/audio/` to hear in-game audio.
/// Missing files are silently ignored by Bevy's asset server.
fn setup_audio(mut cfg: ResMut<SfxConfig>) {
    cfg.register(
        SfxEvent::MiningComplete,
        vec![
            "survival_terrain/audio/impactMining_000.ogg",
            "survival_terrain/audio/impactMining_001.ogg",
            "survival_terrain/audio/impactMining_002.ogg",
            "survival_terrain/audio/impactMining_003.ogg",
            "survival_terrain/audio/impactMining_004.ogg",
        ],
    );
    cfg.register(
        SfxEvent::BlockPlace,
        vec![
            "survival_terrain/audio/impactGeneric_light_000.ogg",
            "survival_terrain/audio/impactGeneric_light_001.ogg",
            "survival_terrain/audio/impactGeneric_light_002.ogg",
        ],
    );
    cfg.register(
        SfxEvent::ItemPickup,
        vec!["survival_terrain/audio/click1.ogg"],
    );
    cfg.register(
        SfxEvent::Footstep(0),
        vec![
            // generic / stone
            "survival_terrain/audio/impactGeneric_light_000.ogg",
            "survival_terrain/audio/impactGeneric_light_001.ogg",
            "survival_terrain/audio/impactGeneric_light_002.ogg",
            "survival_terrain/audio/impactTin_medium_002.ogg",
        ],
    );
}

/// Registers the mob types and the rules that spawn them around the player.
///
/// Both types are the basic mob with a different config: red slimes roam by
/// day, faster purple ones replace them at night and vanish at dawn.
fn setup_mobs(mut registry: ResMut<MobRegistry>, mut rules: ResMut<MobSpawnRules>) {
    registry.register(
        "slime",
        MobConfig {
            chase_speed: 3.0,
            detection_radius: 14.0,
            color: Color::srgb(0.7, 0.15, 0.15),
            ..MobConfig::default()
        },
    );
    registry
        .register_variant("night_slime", "slime", |config| {
            config.chase_speed = 4.5;
            config.attack_damage = 6.0;
            config.color = Color::srgb(0.35, 0.1, 0.6);
        })
        .expect("`slime` was registered just above");

    rules
        .add(
            SpawnRule::new("slime")
                .time(TimeWindow::Day)
                .ring(14.0, 30.0)
                .cap(3),
        )
        .add(
            SpawnRule::new("night_slime")
                .time(TimeWindow::Night)
                .ring(12.0, 28.0)
                .cap(6)
                .despawn_outside_window(true),
        );
}

/// Queues all voxel texture handles for deferred array assembly.
fn setup_textures(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    mut images: ResMut<Assets<Image>>,
) {
    // Pause menu font: the framework embeds NotoSans via `embedded_asset!`
    // and wires it up automatically in `PauseMenuPlugin`, so no explicit
    // `PauseMenuConfig` insert is needed here.

    // Layer 0: Air placeholder — mid-grey 16×16 tile.
    let grey_pixel: Vec<u8> = (0..16 * 16).flat_map(|_| [128u8, 128, 128, 255]).collect();
    let placeholder = Image::new(
        Extent3d {
            width: 16,
            height: 16,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        grey_pixel,
        TextureFormat::Rgba8UnormSrgb,
        // Kept in the main world too: `assemble_texture_array` reads its
        // pixels after the PNGs load, and a RENDER_WORLD-only image loses
        // them at its first extraction.
        RenderAssetUsages::default(),
    );
    let placeholder_handle = images.add(placeholder);

    // Layers 1–9: actual block textures.
    let grass = asset_server.load("survival_terrain/textures/grass_top.png");
    let dirt = asset_server.load("survival_terrain/textures/dirt.png");
    let stone = asset_server.load("survival_terrain/textures/stone.png");
    let sand = asset_server.load("survival_terrain/textures/sand.png");
    let wood = asset_server.load("survival_terrain/textures/wood_log.png");
    let leaves = asset_server.load("survival_terrain/textures/leaves.png");
    let gravel = asset_server.load("survival_terrain/textures/gravel.png");
    let snow = asset_server.load("survival_terrain/textures/snow.png");
    let water = asset_server.load("survival_terrain/textures/water.png");

    commands.insert_resource(PendingTextures {
        handles: vec![
            placeholder_handle,
            grass,
            dirt,
            stone,
            sand,
            wood,
            leaves,
            gravel,
            snow,
            water,
        ],
        assembled: false,
    });
}

/// Waits until all textures are loaded, then assembles them into a
/// `texture_2d_array` and inserts [`ChunkTextureArray`].
fn assemble_texture_array(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    mut pending: ResMut<PendingTextures>,
) {
    if pending.assembled {
        return;
    }

    let all_ready = pending.handles.iter().all(|h| images.contains(h));
    if !all_ready {
        return;
    }

    let mut layer_images: Vec<Image> = Vec::new();
    for handle in &pending.handles {
        let Some(img) = images.get(handle) else {
            return;
        };
        let normalised = normalise_to_rgba32(img);
        layer_images.push(normalised);
    }

    let array_image = build_texture_array(&layer_images);
    let array_handle = images.add(array_image);

    commands.insert_resource(ChunkTextureArray {
        handle: array_handle,
    });
    pending.assembled = true;

    info!(
        "voxel texture array assembled ({} layers)",
        layer_images.len()
    );
}

/// Converts any [`Image`] to 16×16 `Rgba8UnormSrgb` format.
fn normalise_to_rgba32(img: &Image) -> Image {
    const TARGET_W: u32 = 16;
    const TARGET_H: u32 = 16;

    let src_data = img.data.as_deref().unwrap_or(&[]);
    let w = img.width();
    let h = img.height();
    let fmt = img.texture_descriptor.format;

    let rgba: Vec<u8> = match fmt {
        TextureFormat::Rgba8UnormSrgb | TextureFormat::Rgba8Unorm => src_data.to_vec(),
        TextureFormat::R8Unorm => src_data.iter().flat_map(|&r| [r, r, r, 255u8]).collect(),
        TextureFormat::Rg8Unorm => src_data
            .chunks(2)
            .flat_map(|p| [p[0], p[1], 0u8, 255u8])
            .collect(),
        _ => {
            warn!(
                "normalise_to_rgba32: unsupported format {:?}, filling with magenta",
                fmt
            );
            [255u8, 0, 255, 255].repeat((w * h) as usize)
        }
    };

    let scaled = if w == TARGET_W && h == TARGET_H {
        rgba
    } else {
        let mut out = Vec::with_capacity((TARGET_W * TARGET_H * 4) as usize);
        for ty in 0..TARGET_H {
            for tx in 0..TARGET_W {
                let sx = (tx * w / TARGET_W) as usize;
                let sy = (ty * h / TARGET_H) as usize;
                let idx = (sy * w as usize + sx) * 4;
                if idx + 3 < rgba.len() {
                    out.extend_from_slice(&rgba[idx..idx + 4]);
                } else {
                    out.extend_from_slice(&[255u8, 0, 255, 255]);
                }
            }
        }
        out
    };

    Image::new(
        Extent3d {
            width: TARGET_W,
            height: TARGET_H,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        scaled,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    )
}

// ─── Status effects HUD ───────────────────────────────────────────────────────

/// Marker for the status-effects HUD root node (top-right panel, below the
/// block-info text).
#[derive(Component)]
struct EffectsHudRoot;

/// Marker for a single effect row.
#[derive(Component)]
struct EffectHudRow;

/// Spawns the effects HUD root node — initially hidden.
fn spawn_effects_hud(mut commands: Commands) {
    commands.spawn((
        EffectsHudRoot,
        Node {
            position_type: PositionType::Absolute,
            // Below the block-info text, which sits in the same corner and has
            // two lines when a voxel is in view.
            top: Val::Px(52.0),
            right: Val::Px(8.0),
            flex_direction: FlexDirection::Column,
            row_gap: Val::Px(4.0),
            ..default()
        },
        Visibility::Hidden,
    ));
}

/// Rebuilds the effects HUD every frame from the active effects.
fn update_effects_hud(
    effects: Res<ActiveEffectSet>,
    registry: Res<EffectRegistry>,
    pause: Res<State<PauseState>>,
    mut root_q: Query<(Entity, &mut Visibility), With<EffectsHudRoot>>,
    row_q: Query<Entity, With<EffectHudRow>>,
    mut commands: Commands,
) {
    // 1. Despawn all existing rows.
    for entity in &row_q {
        commands.entity(entity).despawn();
    }

    let Ok((root_entity, mut root_vis)) = root_q.single_mut() else {
        return;
    };

    // 2. Hide when no active effects, and while a menu is open.
    if effects.is_empty() || *pause.get() != PauseState::Playing {
        *root_vis = Visibility::Hidden;
        return;
    }

    // 3. Show panel.
    *root_vis = Visibility::Visible;

    // 4. Spawn one row per active effect.
    // Sorted by id, so a newly applied effect does not reorder the rows.
    let mut active_effects: Vec<_> = effects.iter().collect();
    active_effects.sort_by(|a, b| a.id().as_str().cmp(b.id().as_str()));
    for active in active_effects {
        let Some(definition) = registry.get(active.id().as_str()) else {
            continue;
        };
        let c = definition
            .get_attribute("color")
            .and_then(ContentValue::as_color)
            .unwrap_or([1.0; 4]);
        let first_char = definition
            .display_name()
            .chars()
            .next()
            .unwrap_or('?')
            .to_string();
        let secs_text = format!("{:.0}s", active.remaining_secs().unwrap_or(0.0));

        // Icon square (28×28) with first letter centred inside.
        let icon = commands
            .spawn((
                Node {
                    width: Val::Px(28.0),
                    height: Val::Px(28.0),
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::Center,
                    ..default()
                },
                BackgroundColor(Color::srgba(c[0], c[1], c[2], c[3])),
            ))
            .with_children(|icon_root| {
                icon_root.spawn((
                    Text::new(first_char),
                    TextFont {
                        font_size: 16.0,
                        ..default()
                    },
                    TextColor(Color::WHITE),
                ));
            })
            .id();

        // Duration label.
        let label = commands
            .spawn((
                Text::new(secs_text),
                TextFont {
                    font_size: 14.0,
                    ..default()
                },
                TextColor(Color::WHITE),
                Node {
                    margin: UiRect::left(Val::Px(6.0)),
                    align_self: AlignSelf::Center,
                    ..default()
                },
            ))
            .id();

        // Row (horizontal flex).
        let row = commands
            .spawn((
                EffectHudRow,
                Node {
                    flex_direction: FlexDirection::Row,
                    align_items: AlignItems::Center,
                    ..default()
                },
            ))
            .add_children(&[icon, label])
            .id();

        commands.entity(root_entity).add_child(row);
    }
}

/// Test keys: each applies one effect at a level for some seconds.
fn debug_apply_effects(
    keys: Res<ButtonInput<KeyCode>>,
    registry: Res<EffectRegistry>,
    mut effects: ResMut<ActiveEffectSet>,
) {
    for (key, id, level, secs) in [
        (KeyCode::F5, "speed", 2, 10.0),
        (KeyCode::F6, "regeneration", 2, 15.0),
        (KeyCode::F7, "poison", 2, 8.0),
        (KeyCode::F8, "jump_boost", 3, 20.0),
        (KeyCode::KeyP, "haste", 2, 30.0),
    ] {
        if keys.just_pressed(key) {
            let _ = effects.apply_instance(EffectInstance::new(id, Some(secs), level), &registry);
        }
    }
}

// ─── Inventory UI ─────────────────────────────────────────────────────────────

/// Marker for the root inventory overlay node.
#[derive(Component)]
struct InventoryUiRoot;

/// Marker for individual inventory slot nodes: hotbar slots `0..9`, then the
/// equipment slot as index 9.
#[derive(Component)]
struct InventorySlotNode(usize);

/// Spawns the inventory overlay: the 9 hotbar slots and the equipment slot
/// (hidden by default, toggle with E).
fn spawn_inventory_ui(mut commands: Commands) {
    const COLS: usize = HOTBAR_SLOTS + 1;
    const ROWS: usize = 1;
    const SLOT_SIZE: f32 = 44.0;
    const GAP: f32 = 4.0;

    commands
        .spawn((
            InventoryUiRoot,
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                display: Display::Flex,
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..default()
            },
            BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.65)),
            Visibility::Hidden,
            ZIndex(200),
        ))
        .with_children(|root| {
            // Title
            root.spawn((
                Text::new("Inventory"),
                TextFont {
                    font_size: 20.0,
                    ..default()
                },
                TextColor(Color::WHITE),
                Node {
                    margin: UiRect::bottom(Val::Px(12.0)),
                    ..default()
                },
            ));

            // Grid container
            root.spawn(Node {
                display: Display::Grid,
                grid_template_columns: vec![RepeatedGridTrack::px(
                    GridTrackRepetition::Count(COLS as u16),
                    SLOT_SIZE,
                )],
                column_gap: Val::Px(GAP),
                row_gap: Val::Px(GAP),
                ..default()
            })
            .with_children(|grid| {
                for i in 0..(COLS * ROWS) {
                    grid.spawn((
                        InventorySlotNode(i),
                        Node {
                            width: Val::Px(SLOT_SIZE),
                            height: Val::Px(SLOT_SIZE),
                            ..default()
                        },
                        BackgroundColor(Color::srgba(0.15, 0.15, 0.15, 0.9)),
                    ))
                    .with_children(|slot| {
                        slot.spawn((
                            Text::new(""),
                            TextFont {
                                font_size: 11.0,
                                ..default()
                            },
                            TextColor(Color::WHITE),
                            Node {
                                position_type: PositionType::Absolute,
                                bottom: Val::Px(2.0),
                                right: Val::Px(4.0),
                                ..default()
                            },
                        ));
                    });
                }
            });
        });
}

/// Toggles the inventory overlay on E key.
fn toggle_inventory_ui(
    keys: Res<ButtonInput<KeyCode>>,
    mut root_q: Query<&mut Visibility, With<InventoryUiRoot>>,
) {
    if keys.just_pressed(KeyCode::KeyE)
        && let Ok(mut vis) = root_q.single_mut()
    {
        *vis = if *vis == Visibility::Hidden {
            Visibility::Visible
        } else {
            Visibility::Hidden
        };
    }
}

/// Updates each slot's color and count text from the player inventory.
fn update_inventory_ui(
    container_q: Query<&PlayerInventory<DefaultItem>>,
    mut slot_q: Query<(&InventorySlotNode, &mut BackgroundColor, &Children)>,
    mut text_q: Query<&mut Text>,
) {
    let Ok(container) = container_q.single() else {
        return;
    };

    for (slot_node, mut bg, children) in &mut slot_q {
        let item_slot = if slot_node.0 == HOTBAR_SLOTS {
            container.equipment()
        } else {
            container.hotbar_slot(slot_node.0)
        };

        if let Some(slot) = item_slot {
            let c = slot.item.color();
            *bg = BackgroundColor(Color::srgba(c[0], c[1], c[2], c[3]));
            if let Some(&child) = children.first()
                && let Ok(mut text) = text_q.get_mut(child)
            {
                *text = Text::new(slot.count.to_string());
            }
        } else {
            *bg = BackgroundColor(Color::srgba(0.15, 0.15, 0.15, 0.9));
            if let Some(&child) = children.first()
                && let Ok(mut text) = text_q.get_mut(child)
            {
                *text = Text::new("");
            }
        }
    }
}
