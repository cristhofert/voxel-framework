//! Visual check of the optional presentation features of the 0.13 line.
//!
//! An asteroid field with the player and the quick-start bundle. Every flag
//! turns on one feature, so an automation script can look at it; without
//! flags the example draws what `VoxelPlugin` draws. This is a test bench,
//! not a starting point for a game: `basic_world` is that.
//!
//! Run with:
//!   cargo run --example visual_check --features asteroid -- --static-sky --particles
//!
//! Flags (combine them freely):
//!   --particles             `AmbientParticlesPlugin` with a visible field
//!   --asteroid-classes      two asteroid classes; the origin asteroid is
//!                           silicon crystal with an iron-ore crust
//!   --camera-response       field of view and lean that follow the speed
//!   --crosshair             idle dot, targeting diamond, `CrosshairTargetPlugin`
//!   --mining-overlay        `MiningOverlayPlugin` with four colored stages;
//!                           `M` advances the progress on the voxel in view
//!   --hotbar-style          `HotbarSlotStyle` and `HotbarPickupPulse`;
//!                           `P` picks up one rock fragment
//!   --lighting              `SceneLightingPlugin`, a `Headlamp` on the player
//!                           (`H` toggles it) and `PlacedLightsPlugin`
//!                           (`L` places a light on the voxel in view)
//!   --static-sky            `SkyboxMode::Static` with three layers
//!   --font-display <file>   `UiFonts::display` read from a font file
//!   --font-text <file>      `UiFonts::text` read from a font file
//!   --hud-panels            `VoxelHudPlugin` with a text panel and a bar on
//!                           the left edge and a text panel on the right edge
//!   --visor                 `HudMode::Visor`, with the parameters below
//!                           (each defaults to `VisorHudConfig::default()`);
//!                           `V` switches between flat and visor at runtime
//!   --visor-tilt <deg>      `hotbar_tilt_deg`
//!   --visor-curve <slots>   `hotbar_curve`
//!   --visor-gap <slots>     `slot_gap`
//!   --visor-side <deg>      `side_tilt_deg`
//!   --visor-perspective <w> `perspective`
//!   --visor-backdrop <a>    `panel_backdrop_alpha`
//!   --hotbar-bottom <px>    `HotbarPlacement::new(px)`
//!   --nearest-images        `ImagePlugin::default_nearest()`, as pixel-art
//!                           games use: shows that visor text stays smooth
//!
//! Built with `--features automation`, `--automation <script.json>` runs the
//! steps in the file and exits, and `--automation-remote <port>` serves the
//! remote endpoint. The scripts are in `examples/automation/visual_check_*.json`
//! and the results in `docs/verification/0.13.0-and-0.13.1.md`.

use std::sync::Arc;

use bevy::prelude::*;
use voxel_framework::generator::asteroid::{
    AsteroidClass, AsteroidConfigToml, AsteroidGenerator, AsteroidMaterials, AsteroidMineral,
    AsteroidVoxel, MineralPlacement,
};
use voxel_framework::interaction::mining::ToolStats;
use voxel_framework::player::{Player, PlayerPlugin};
use voxel_framework::prelude::*;

/// Where the player starts: in front of the origin asteroid, looking at it
/// along `-Z`.
const SPAWN: Vec3 = Vec3::new(0.0, 0.0, 60.0);

/// How far `M`, `L` and the crosshair adapter look for a voxel.
const REACH: f32 = 80.0;

fn has_flag(flag: &str) -> bool {
    std::env::args().any(|arg| arg == flag)
}

/// Value that follows `flag` on the command line, if the flag is present.
fn flag_value(flag: &str) -> Option<String> {
    let args: Vec<String> = std::env::args().collect();
    args.windows(2).find(|w| w[0] == flag).map(|w| w[1].clone())
}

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

fn main() -> AppExit {
    #[cfg(not(feature = "automation"))]
    if flag_value("--automation").is_some() || flag_value("--automation-remote").is_some() {
        eprintln!("automation flags need the example built with `--features automation`");
        std::process::exit(2);
    }

    let world_config = WorldConfig {
        world_name: "visual_check".into(),
        spawn_position: SPAWN.to_array(),
        load_distance: 96.0,
        unload_distance: 128.0,
        ..default()
    };
    let asteroids = AsteroidConfigToml::default().to_config();
    let generator = if has_flag("--asteroid-classes") {
        AsteroidGenerator::with_materials(asteroids, asteroid_classes())
    } else {
        AsteroidGenerator::new(asteroids)
    };

    let mut app = App::new();
    let images = if has_flag("--nearest-images") {
        ImagePlugin::default_nearest()
    } else {
        ImagePlugin::default()
    };
    app.add_plugins(DefaultPlugins.set(images))
        .add_plugins(VoxelPlugin::<AsteroidVoxel>::new())
        .add_plugins(GeneratorPlugin::<AsteroidVoxel>::new())
        .add_plugins(PlayerPlugin::<AsteroidVoxel>::new())
        .add_plugins(HotbarContentPlugin::<DefaultItem>::new())
        .add_plugins(PickupNotificationPlugin::<DefaultItem>::new())
        .insert_resource(GeneratorResource::<AsteroidVoxel> {
            generator: Arc::new(generator),
        })
        .insert_resource(PlayerConfig {
            spawn_position: SPAWN,
            speed: 16.0,
            mode: PlayerMode::FreeFlightAnchored,
            ..default()
        })
        .insert_resource(world_config)
        .add_systems(Startup, (setup, fill_container))
        .add_systems(Update, pick_up_on_key);

    if has_flag("--particles") {
        app.insert_resource(AmbientParticlesConfig {
            enabled: true,
            count: 600,
            volume_radius: 24.0,
            size_range: (0.04, 0.14),
            color: Color::srgb(0.85, 0.9, 1.0),
            edge_fade: 0.3,
            drift_speed: 0.4,
            ..default()
        })
        .add_plugins(AmbientParticlesPlugin);
    }

    if has_flag("--camera-response") {
        app.insert_resource(CameraResponseConfig {
            fov_boost_degrees: 15.0,
            lean_degrees: 8.0,
            smoothing_seconds: 0.2,
            ..default()
        });
    }

    if has_flag("--crosshair") {
        app.insert_resource(CrosshairStyles {
            idle: Some(CrosshairStyle {
                shape: CrosshairShape::Dot,
                color: [1.0, 1.0, 1.0, 0.9],
                size: 6.0,
                ..default()
            }),
            targeting: Some(CrosshairStyle {
                shape: CrosshairShape::Diamond,
                color: [1.0, 0.8, 0.1, 1.0],
                size: 22.0,
                thickness: 2.0,
                ..default()
            }),
        })
        .insert_resource(CrosshairReach {
            max_distance: REACH,
        })
        // No `MiningInputPlugin` derives the tool from the hotbar here, so
        // the example sets it: level 1 mines rock and silicon crystal, not
        // iron ore or rare mineral, so the crosshair shows both states.
        .insert_resource(ToolStats {
            tool_level: 1,
            ..default()
        })
        .add_plugins(CrosshairTargetPlugin::<AsteroidVoxel>::new());
    }

    if has_flag("--mining-overlay") {
        app.add_plugins(MiningOverlayPlugin)
            .add_systems(Startup, setup_mining_overlay)
            .add_systems(Update, advance_mining_on_key);
    }

    if has_flag("--hotbar-style") {
        app.insert_resource(HotbarSlotStyle {
            border_width: 1.0,
            border_color: [0.6, 0.6, 0.6, 0.6],
            selected_border_width: 4.0,
            selected_border_color: [1.0, 0.75, 0.1, 1.0],
            empty_slot_alpha: 0.3,
        })
        .insert_resource(HotbarPickupPulse {
            scale: 1.5,
            duration: 1.2,
        });
    }

    if has_flag("--lighting") {
        app.insert_resource(SceneLightingConfig {
            sun: Some(SunConfig {
                color: Color::srgb(1.0, 0.85, 0.6),
                illuminance: 9_000.0,
                direction: Vec3::new(-1.0, -0.4, -0.2),
                shadows_enabled: true,
            }),
            fill: Some(FillLightConfig {
                color: Color::srgb(0.3, 0.45, 1.0),
                illuminance: 1_500.0,
                direction: None,
            }),
            ambient: Some(AmbientConfig {
                color: Color::WHITE,
                brightness: 30.0,
            }),
        })
        .add_plugins((SceneLightingPlugin, HeadlampPlugin, PlacedLightsPlugin))
        .add_systems(
            Update,
            (attach_headlamp, toggle_headlamp, place_light_on_key),
        );
    } else {
        app.add_systems(Startup, spawn_sun);
    }

    // The starfield unless `--static-sky`: the framework default is a plain
    // daytime color, and the pictures of this example are of a starry sky.
    app.insert_resource(SkyboxConfig {
        mode: if has_flag("--static-sky") {
            SkyboxMode::Static(static_sky())
        } else {
            SkyboxMode::Starfield(StarfieldConfig::default())
        },
    });

    let display = flag_value("--font-display");
    let text = flag_value("--font-text");
    if display.is_some() || text.is_some() {
        let mut fonts = app.world_mut().resource_mut::<Assets<Font>>();
        let mut load = |path: Option<String>| match path {
            Some(path) => {
                let bytes = std::fs::read(&path).unwrap_or_else(|error| {
                    eprintln!("cannot read font '{path}': {error}");
                    std::process::exit(2);
                });
                let font = Font::try_from_bytes(bytes).unwrap_or_else(|error| {
                    eprintln!("'{path}' is not a font: {error:?}");
                    std::process::exit(2);
                });
                fonts.add(font)
            }
            None => Handle::default(),
        };
        let ui_fonts = UiFonts::new(load(display), load(text));
        app.insert_resource(ui_fonts);
    }

    if has_flag("--hud-panels") {
        app.add_plugins(VoxelHudPlugin)
            .add_systems(Startup, register_hud_panels);
    }

    if let Some(bottom) = flag_value("--hotbar-bottom").and_then(|v| v.parse::<f32>().ok()) {
        app.insert_resource(HotbarPlacement::new(bottom));
    }
    if has_flag("--visor") {
        let number = |flag: &str| {
            flag_value(flag).map(|value| {
                value.parse::<f32>().unwrap_or_else(|_| {
                    eprintln!("{flag} needs a number, got '{value}'");
                    std::process::exit(2);
                })
            })
        };
        let default = VisorHudConfig::default();
        let visor = HudMode::Visor(VisorHudConfig {
            hotbar_tilt_deg: number("--visor-tilt").unwrap_or(default.hotbar_tilt_deg),
            hotbar_curve: number("--visor-curve").unwrap_or(default.hotbar_curve),
            slot_gap: number("--visor-gap").or(default.slot_gap),
            side_tilt_deg: number("--visor-side").unwrap_or(default.side_tilt_deg),
            perspective: number("--visor-perspective").unwrap_or(default.perspective),
            panel_backdrop_alpha: number("--visor-backdrop").or(default.panel_backdrop_alpha),
        });
        app.insert_resource(visor)
            .insert_resource(ConfiguredVisor(visor))
            .add_systems(Update, toggle_visor_on_key);
    }

    #[cfg(feature = "automation")]
    app.add_plugins(automation_plugin());

    app.run()
}

/// Two classes: the default rock asteroid, and a silicon-crystal one with an
/// iron-ore crust that the origin asteroid is forced to use.
fn asteroid_classes() -> AsteroidMaterials<AsteroidVoxel> {
    let crystal = AsteroidClass::new(AsteroidVoxel::SiliconCrystal).with_mineral(
        AsteroidMineral::new(AsteroidVoxel::IronOre, 0.0, 7)
            .with_placement(MineralPlacement::RadialBand { min: 0.8, max: 1.2 }),
    );
    AsteroidMaterials::new(vec![AsteroidClass::default(), crystal]).with_origin_class(1)
}

/// A dark blue sky with a band of twinkling diamonds near the horizon, a
/// patch of large orange quads and an even field of small white cubes.
fn static_sky() -> StaticSkyConfig {
    StaticSkyConfig {
        background: Color::srgb(0.02, 0.03, 0.08),
        seed: 7,
        layers: vec![
            SkyLayer {
                count: 600,
                size: SkyRange::new(0.6, 1.2),
                ..default()
            },
            SkyLayer {
                shape: SkyShape::Diamond,
                count: 300,
                size: SkyRange::new(2.0, 5.0),
                colors: vec![
                    (Color::srgb(0.4, 0.8, 1.0), 3.0),
                    (Color::srgb(1.0, 0.4, 0.9), 1.0),
                ],
                placement: SkyPlacement::Scattered,
                region: SkyRegion::band(-10f32.to_radians(), 20f32.to_radians()),
                animation: Some(SkyTwinkle {
                    amplitude: 0.7,
                    period: SkyRange::new(1.0, 3.0),
                    groups: 4,
                }),
                ..default()
            },
            SkyLayer {
                shape: SkyShape::Quad,
                count: 40,
                size: SkyRange::new(8.0, 16.0),
                colors: vec![(Color::srgb(1.0, 0.55, 0.15), 1.0)],
                placement: SkyPlacement::Scattered,
                region: SkyRegion::cap(Vec3::new(0.3, 0.4, -1.0), 12f32.to_radians()),
                ..default()
            },
        ],
        ..default()
    }
}

fn setup(mut viewer: ResMut<ViewerPosition>) {
    viewer.position = SPAWN;
}

fn spawn_sun(mut commands: Commands) {
    commands.spawn((
        DirectionalLight {
            illuminance: 12_000.0,
            shadows_enabled: true,
            ..default()
        },
        Transform::from_xyz(100.0, 200.0, 100.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
}

/// A hotbar with occupied and empty slots, so `empty_slot_alpha` shows.
fn fill_container(mut commands: Commands, mut icons: ResMut<ItemIconPalette<DefaultItem>>) {
    icons.register_voxel(DefaultItem::Cobblestone, AsteroidVoxel::Rock);
    icons.register_voxel(DefaultItem::Coal, AsteroidVoxel::SiliconCrystal);
    icons.register_voxel(DefaultItem::IronOre, AsteroidVoxel::IronOre);
    let mut container = PlayerInventory::<DefaultItem>::new();
    for (index, item, count) in [
        (0, DefaultItem::Cobblestone, 4),
        (1, DefaultItem::Coal, 12),
        (4, DefaultItem::IronOre, 3),
    ] {
        container
            .set_hotbar_slot(index, Some(InventorySlot { item, count }))
            .unwrap();
    }
    commands.spawn(container);
}

/// `P` adds one cobblestone to the container and announces it, as a real
/// pickup would.
fn pick_up_on_key(
    keys: Res<ButtonInput<KeyCode>>,
    mut containers: Query<&mut PlayerInventory<DefaultItem>>,
    mut picked: MessageWriter<ItemPickedUp<DefaultItem>>,
) {
    if !keys.just_pressed(KeyCode::KeyP) {
        return;
    }
    let Ok(mut container) = containers.single_mut() else {
        return;
    };
    let item = DefaultItem::Cobblestone;
    let count = 1 - container.add(item, 1);
    if count > 0 {
        picked.write(ItemPickedUp { item, count });
    }
}

/// Four stages, from a faint white tint to a strong red one.
fn setup_mining_overlay(
    mut config: ResMut<MiningOverlayConfig>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    config.stages = [
        Color::srgba(1.0, 1.0, 1.0, 0.25),
        Color::srgba(1.0, 0.85, 0.2, 0.4),
        Color::srgba(1.0, 0.5, 0.1, 0.55),
        Color::srgba(1.0, 0.1, 0.1, 0.7),
    ]
    .into_iter()
    .map(|color| MiningOverlayStage {
        material: materials.add(StandardMaterial {
            base_color: color,
            alpha_mode: AlphaMode::Blend,
            unlit: true,
            ..default()
        }),
        mesh: None,
    })
    .collect();
}

/// The voxel straight ahead of the camera, if one is within [`REACH`].
fn voxel_in_view(
    camera: &Query<&GlobalTransform, With<InteractionCamera>>,
    manager: &ChunkManager,
    chunks: &Query<&Chunk<AsteroidVoxel>>,
) -> Option<RaycastHit> {
    let camera = camera.single().ok()?;
    raycast(
        camera.translation(),
        camera.forward().as_vec3(),
        REACH,
        manager,
        chunks,
    )
}

/// `M` targets the voxel in view and adds a quarter to the progress, wrapping
/// back to zero after the last stage. The example writes `MiningState`
/// itself instead of calling `tick_mining`, so the voxel never breaks.
fn advance_mining_on_key(
    keys: Res<ButtonInput<KeyCode>>,
    camera: Query<&GlobalTransform, With<InteractionCamera>>,
    manager: Res<ChunkManager>,
    chunks: Query<&Chunk<AsteroidVoxel>>,
    mut state: ResMut<MiningState>,
) {
    if !keys.just_pressed(KeyCode::KeyM) {
        return;
    }
    let Some(hit) = voxel_in_view(&camera, &manager, &chunks) else {
        state.target = None;
        return;
    };
    let target = (hit.chunk_coord, hit.local);
    if state.target != Some(target) {
        state.target = Some(target);
        state.progress = 0.0;
    } else {
        state.progress = if state.progress >= 0.75 {
            0.0
        } else {
            state.progress + 0.25
        };
    }
}

fn attach_headlamp(
    mut commands: Commands,
    players: Query<Entity, (With<Player>, Without<Headlamp>)>,
) {
    for player in &players {
        commands.entity(player).insert(Headlamp {
            color: Color::srgb(1.0, 0.95, 0.8),
            intensity: 2_000_000.0,
            range: 80.0,
            outer_angle: 0.45,
            inner_angle: 0.3,
            shadows_enabled: true,
            ..default()
        });
    }
}

fn toggle_headlamp(keys: Res<ButtonInput<KeyCode>>, mut lamps: Query<&mut Headlamp>) {
    if keys.just_pressed(KeyCode::KeyH) {
        for mut lamp in &mut lamps {
            lamp.toggle();
        }
    }
}

/// `L` records a green point light one voxel out from the face in view.
fn place_light_on_key(
    keys: Res<ButtonInput<KeyCode>>,
    camera: Query<&GlobalTransform, With<InteractionCamera>>,
    manager: Res<ChunkManager>,
    chunks: Query<&Chunk<AsteroidVoxel>>,
    mut lights: ResMut<PlacedLights>,
) {
    if !keys.just_pressed(KeyCode::KeyL) {
        return;
    }
    let Some(hit) = voxel_in_view(&camera, &manager, &chunks) else {
        return;
    };
    let voxel = (hit.position + hit.face_normal).floor().as_ivec3();
    lights.insert(
        voxel,
        PlacedLight {
            color: Color::srgb(0.2, 1.0, 0.4),
            intensity: 400_000.0,
            range: 20.0,
            ..default()
        },
    );
}

/// Neutral HUD panels on both edges, so the side zones of the visor have
/// something to turn.
fn register_hud_panels(mut registry: ResMut<HudRegistry>, mut values: ResMut<HudValueSet>) {
    let left = HudPlacement::new(HudAnchor::CenterLeft);
    let right = HudPlacement::new(HudAnchor::CenterRight);
    for definition in [
        HudElementDefinition::new(
            "left.title",
            HudPresentation::Text(HudText::new("left.title")),
        )
        .placement(left)
        .order(0),
        HudElementDefinition::new("left.bar", HudPresentation::Bar(HudBar::new("left.bar")))
            .placement(left)
            .order(1),
        HudElementDefinition::new(
            "left.line",
            HudPresentation::Text(HudText::new("left.line")),
        )
        .placement(left)
        .order(2),
        HudElementDefinition::new(
            "right.title",
            HudPresentation::Text(HudText::new("right.title")),
        )
        .placement(right)
        .order(0),
        HudElementDefinition::new(
            "right.line",
            HudPresentation::Text(HudText::new("right.line")),
        )
        .placement(right)
        .order(1),
    ] {
        registry.register(definition).expect("unique HUD ids");
    }
    for (id, value) in [
        ("left.title", HudValue::from("Left panel")),
        ("left.line", HudValue::from("Second line of text")),
        ("right.title", HudValue::from("Right panel")),
        ("right.line", HudValue::from("Another line")),
    ] {
        values.insert_or_replace(id, value);
    }
    values.insert_or_replace(
        "left.bar",
        HudScalar::new(0.7, 0.0, 1.0).expect("valid scalar"),
    );
}

/// The visor configuration given on the command line, for `V`.
#[derive(Resource, Clone, Copy)]
struct ConfiguredVisor(HudMode);

fn toggle_visor_on_key(
    keys: Res<ButtonInput<KeyCode>>,
    configured: Res<ConfiguredVisor>,
    mut mode: ResMut<HudMode>,
) {
    if keys.just_pressed(KeyCode::KeyV) {
        *mode = if *mode == HudMode::Flat {
            configured.0
        } else {
            HudMode::Flat
        };
    }
}
