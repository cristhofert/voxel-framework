//! Basic world example — minimal voxel-framework demo with texture array.
//!
//! Controls: WASD / Space / Shift / Q+E world-aligned snap roll (showcases
//! `RollMode::Snap`; the library default is `RollMode::Continuous`) / mouse look.
//! Escape — pause menu  |  Left click — lock cursor.
//!
//! Built with `--features automation`, the example also accepts two flags of
//! its own (the framework never reads the command line):
//!   --automation <script.json>   run the steps in the file, then exit
//!   --automation-remote <port>   serve the remote endpoint on 127.0.0.1
//!
//! `--outlines` draws every pause-menu and settings button with an outline of
//! one color per interaction state: white idle, yellow under the cursor, red
//! while pressed (see `examples/automation/button_outlines.py`).
//!
//! `--game-settings` adds two options of the game's own to the settings
//! screen, a toggle (`Sun shadows`) and a stepper (`Flight speed`), and keeps
//! the settings with `SettingsPlugin` instead of this example's own save
//! system, so they are saved under `custom` in `settings.json` and loaded at
//! the next start (see `examples/automation/game_settings_change.json`).
//! For example:
//!   cargo run --example basic_world --features automation -- \
//!       --automation examples/automation/pause_menu.json
//!
//! Textures (32×32 PNGs from assets/basic_world/textures/):
//!   Layer 0 — Air placeholder (grey, programmatically generated)
//!   Layer 1 — Rock         → stone.png
//!   Layer 2 — IronOre      → iron_ore.png
//!   Layer 3 — SiliconCrystal → crystal.png
//!   Layer 4 — RareMineral  → rare_ore.png

use bevy::asset::RenderAssetUsages;
use bevy::audio::{AudioPlayer, AudioSource, PlaybackSettings};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use std::sync::Arc;
use voxel_framework::audio::{SfxConfig, SfxEvent, SfxRequest};
use voxel_framework::player::PlayerPlugin;
use voxel_framework::prelude::*;

/// Handles to the voxel textures pending assembly into a texture array.
#[derive(Resource)]
struct PendingTextures {
    handles: Vec<Handle<Image>>,
    assembled: bool,
}

/// Reads `--world <name>` from CLI args.  Falls back to `default_name`.
///
/// Load order:
/// 1. `worlds/<name>/world.json` — if the world has been run before, load from
///    the self-contained manifest written by [`WorldManifestPlugin`].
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
    let manifest_path = format!("worlds/{}/world.json", name);
    if std::path::Path::new(&manifest_path).exists() {
        return WorldConfig::from_world_dir(&name);
    }

    // Fall back to the TOML template for the first run.
    let toml_path = format!("examples/{}.toml", name);
    WorldConfig::from_file(&toml_path)
        .inspect_err(|e| eprintln!("No se pudo cargar '{toml_path}': {e}. Usando defaults."))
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

/// Outlines drawn by `--outlines`: a distinct color per interaction state, so
/// a screenshot shows which state each button is in.
fn demo_button_outlines() -> PauseMenuButtonOutlines {
    let outline = ButtonOutline {
        width: 3.0,
        normal: Color::WHITE,
        hovered: Color::srgb(1.0, 0.85, 0.0),
        pressed: Color::srgb(1.0, 0.1, 0.1),
    };
    PauseMenuButtonOutlines {
        button: Some(outline),
        secondary_button: Some(outline),
    }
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

    let mut world_config = load_world_config("basic_world");
    let generator = world_config.build_asteroid_generator();
    let spawn_pos = Vec3::from_array(world_config.spawn_position);

    let mut player_config = PlayerConfig {
        spawn_position: spawn_pos,
        speed: 16.0,
        // Anchored free flight: level horizon, pitch ±89°, Q/E switch the
        // world-space anchor axis.
        mode: PlayerMode::FreeFlightAnchored,
        ..default()
    };

    let mut sfx_config = SfxConfig::new();
    sfx_config.register(
        SfxEvent::Mining,
        vec![
            "basic_world/audio/impactMining_000.ogg",
            "basic_world/audio/impactMining_001.ogg",
            "basic_world/audio/impactMining_002.ogg",
            "basic_world/audio/impactMining_003.ogg",
            "basic_world/audio/impactMining_004.ogg",
        ],
    );
    sfx_config.register(
        SfxEvent::MiningComplete,
        vec![
            "basic_world/audio/impactGeneric_light_000.ogg",
            "basic_world/audio/impactGeneric_light_001.ogg",
            "basic_world/audio/impactGeneric_light_002.ogg",
        ],
    );
    sfx_config.register(
        SfxEvent::BlockPlace,
        vec!["basic_world/audio/impactTin_medium_002.ogg"],
    );
    sfx_config.register(
        SfxEvent::ItemPickup,
        vec!["basic_world/audio/rollover1.ogg"],
    );
    sfx_config.register(
        SfxEvent::HotbarScroll,
        vec!["basic_world/audio/rollover1.ogg"],
    );
    sfx_config.register(SfxEvent::PauseOpen, vec!["basic_world/audio/click1.ogg"]);
    sfx_config.register(SfxEvent::PauseClose, vec!["basic_world/audio/click1.ogg"]);

    // With `--game-settings`, `SettingsPlugin` loads and saves the settings;
    // otherwise this example does it by hand.
    let game_settings = std::env::args().any(|arg| arg == "--game-settings");

    // Apply persisted settings if available
    if !game_settings && let Some(saved) = PersistedSettings::load(&world_config.world_name) {
        player_config.fov_degrees = saved.fov_degrees;
        player_config.sensitivity = (saved.sensitivity_pct.clamp(10, 100) as f32) / 100.0;
        world_config.load_distance = (saved.render_distance_chunks as f32) * 16.0;
        world_config.unload_distance = world_config.load_distance + 32.0;
        sfx_config.volume = saved.sfx_volume;
    }

    let world_name = world_config.world_name.clone();
    let mut app = App::new();
    app.add_plugins(DefaultPlugins)
        .add_plugins(VoxelPlugin::<DefaultVoxel>::new())
        .add_plugins(GeneratorPlugin::<DefaultVoxel>::new())
        .add_plugins(PersistencePlugin::<DefaultVoxel>::with_world(
            &world_config.world_name,
        ))
        .add_plugins(PauseMenuPlugin)
        .add_plugins(PlayerPlugin::<DefaultVoxel>::with_world(
            &world_config.world_name,
        ))
        .add_plugins(WorldManifestPlugin::<DefaultVoxel, DefaultItem>::new(
            "DefaultVoxel",
        ))
        .insert_resource(sfx_config)
        .insert_resource(GeneratorResource::<DefaultVoxel> {
            generator: Arc::new(generator),
        })
        .insert_resource(world_config)
        .insert_resource(player_config)
        .add_systems(Startup, setup)
        .add_systems(Update, (play_sfx, assemble_texture_array));

    if game_settings {
        app.add_plugins(SettingsPlugin::with_world(world_name))
            .register_setting(SettingDef::toggle("sun_shadows", "Sun shadows", true))
            .register_setting(SettingDef::stepper(
                "flight_speed",
                "Flight speed",
                8.0,
                32.0,
                4.0,
                16.0,
            ))
            .add_systems(Update, apply_game_settings);
    } else {
        app.add_systems(Update, handle_save_settings);
    }

    if std::env::args().any(|arg| arg == "--outlines") {
        app.insert_resource(demo_button_outlines());
    }

    #[cfg(feature = "automation")]
    app.add_plugins(automation_plugin());

    app.run()
}

/// Persists current in-memory settings (FOV, volume, render distance, sensitivity)
/// to `worlds/{world_name}/settings.json` whenever the pause-menu Settings submenu
/// is closed via the Back button.
fn handle_save_settings(
    mut reader: MessageReader<SaveSettingsRequest>,
    player_config: Res<PlayerConfig>,
    sfx_config: Res<SfxConfig>,
    world_config: Res<WorldConfig>,
) {
    for _ in reader.read() {
        let settings = PersistedSettings {
            fov_degrees: player_config.fov_degrees,
            sfx_volume: sfx_config.volume,
            render_distance_chunks: (world_config.load_distance / 16.0).round() as u32,
            sensitivity_pct: (player_config.sensitivity * 100.0).round() as u32,
        };
        settings.save(&world_config.world_name);
    }
}

/// Applies the options registered with `--game-settings` when the player
/// changes them, and at startup when the saved value is not the default.
fn apply_game_settings(
    mut changed: MessageReader<SettingChanged>,
    settings: Res<CustomSettings>,
    mut lights: Query<&mut DirectionalLight>,
    mut players: Query<&mut Player>,
) {
    for change in changed.read() {
        match change.key.as_str() {
            "sun_shadows" => {
                let on = settings.bool("sun_shadows").unwrap_or(true);
                for mut light in &mut lights {
                    light.shadows_enabled = on;
                }
            }
            "flight_speed" => {
                let speed = settings.number("flight_speed").unwrap_or(16.0);
                for mut player in &mut players {
                    player.speed = speed;
                }
            }
            _ => {}
        }
    }
}

fn play_sfx(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    sfx_config: Res<SfxConfig>,
    mut sfx_reader: bevy::ecs::message::MessageReader<SfxRequest>,
    mut seed: Local<u64>,
) {
    for request in sfx_reader.read() {
        *seed = seed.wrapping_add(1);
        if let Some(path) = sfx_config.pick_path(&request.event, *seed) {
            let handle = asset_server.load::<AudioSource>(path.to_string());
            commands.spawn((AudioPlayer(handle), PlaybackSettings::ONCE));
        }
    }
}

fn setup(
    mut commands: Commands,
    mut viewer: ResMut<ViewerPosition>,
    config: Res<PlayerConfig>,
    asset_server: Res<AssetServer>,
    mut images: ResMut<Assets<Image>>,
) {
    viewer.position = config.spawn_position;

    commands.spawn((
        DirectionalLight {
            illuminance: 15_000.0,
            shadows_enabled: true,
            ..default()
        },
        Transform::from_xyz(100.0, 200.0, 100.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));

    // Layer 0: Air placeholder — a 32×32 mid-grey tile (not rendered in practice
    // because Air voxels produce no geometry, but the array slot must exist).
    let grey_pixel: Vec<u8> = (0..32 * 32).flat_map(|_| [128u8, 128, 128, 255]).collect();
    let placeholder = Image::new(
        Extent3d {
            width: 32,
            height: 32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        grey_pixel,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    );
    let placeholder_handle = images.add(placeholder);

    // Layers 1–4: Load actual block textures.
    let stone = asset_server.load("basic_world/textures/stone.png");
    let iron = asset_server.load("basic_world/textures/iron_ore.png");
    let silicon = asset_server.load("basic_world/textures/crystal.png");
    let rare = asset_server.load("basic_world/textures/rare_ore.png");

    commands.insert_resource(PendingTextures {
        handles: vec![placeholder_handle, stone, iron, silicon, rare],
        assembled: false,
    });
}

/// Waits until all voxel textures are loaded, then assembles them into a
/// `texture_2d_array` and inserts [`ChunkTextureArray`].
fn assemble_texture_array(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    mut pending: ResMut<PendingTextures>,
) {
    if pending.assembled {
        return;
    }

    // Wait until all image assets are available in the Assets<Image> store.
    // We don't use is_loaded_with_dependencies because it requires all
    // RecursiveDependencies to be Loaded, which can stall for certain PNG formats.
    let all_ready = pending.handles.iter().all(|h| images.contains(h));
    if !all_ready {
        return;
    }

    // Collect images and normalise them to Rgba8UnormSrgb 32×32.
    // Bevy may decode PNGs to different formats depending on the source;
    // we convert any grayscale / palette images to RGBA here.
    let mut layer_images: Vec<Image> = Vec::new();
    for handle in &pending.handles {
        let Some(img) = images.get(handle) else {
            return;
        };
        let normalised = normalise_to_rgba32(img);
        layer_images.push(normalised);
    }

    // Build the texture array and add it to the asset store.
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

/// Converts any [`Image`] to 32×32 `Rgba8UnormSrgb` format.
///
/// Bevy decodes PNGs into the format matching their colour type
/// (e.g. 8-bit grayscale → `R8Unorm`, 8-bit palette → `Rgba8UnormSrgb`).
/// The texture array requires all layers to share the same format,
/// so we normalise everything to `Rgba8UnormSrgb` here.
fn normalise_to_rgba32(img: &Image) -> Image {
    const TARGET_W: u32 = 32;
    const TARGET_H: u32 = 32;

    let src_data = img.data.as_deref().unwrap_or(&[]);
    let w = img.width();
    let h = img.height();
    let fmt = img.texture_descriptor.format;

    // Convert pixel data to RGBA8 depending on source format.
    let rgba: Vec<u8> = match fmt {
        TextureFormat::Rgba8UnormSrgb | TextureFormat::Rgba8Unorm => {
            // Already RGBA8 — copy as-is (possibly resize below).
            src_data.to_vec()
        }
        TextureFormat::R8Unorm => {
            // Grayscale → RGBA (replicate R into G/B, set A=255).
            src_data.iter().flat_map(|&r| [r, r, r, 255u8]).collect()
        }
        TextureFormat::Rg8Unorm => {
            // RG → RGBA (R=R, G=G, B=0, A=255).
            src_data
                .chunks(2)
                .flat_map(|p| [p[0], p[1], 0u8, 255u8])
                .collect()
        }
        _ => {
            // Fallback: fill with a bright magenta so missing textures are obvious.
            warn!(
                "normalise_to_rgba32: unsupported format {:?}, filling with magenta",
                fmt
            );
            vec![255u8, 0, 255, 255].repeat((w * h) as usize)
        }
    };

    // Simple nearest-neighbour scale to 32×32 if needed.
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
