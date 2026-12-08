//! UI styling over bright terrain: the loading screen layout and the text
//! shadow of a retained HUD element.
//!
//! The world is a flat plane of snow seen from above, the worst background
//! for white text. While it loads, the loading screen shows a heading, a
//! progress line in percent and a thin bar ([`LoadingScreenLayout`]). Once it
//! is loaded, a HUD text element without a panel sits in the middle of the
//! screen, over the snow.
//!
//! Run with:
//!   cargo run --example ui_styling
//!
//! Flags:
//!   --text-shadow                 insert `UiTextShadow::default()`
//!   --generation-delay-ms <ms>    wait that long in every chunk generation, so
//!                                 the loading screen stays up long enough to
//!                                 be seen below 100%
//!
//! Built with `--features automation`, `--automation <script.json>` runs the
//! steps in the file and exits, for example
//! `examples/automation/ui_styling.json`.

use std::sync::Arc;
use std::time::Duration;

use bevy::ecs::message::MessageWriter;
use bevy::prelude::*;
use voxel_framework::prelude::*;

/// Heading of the loading screen. The automation script waits for it.
const LOADING_HEADING: &str = "Charting the field";

/// Snow below `y = 0`, air above. Every generation waits `delay` first.
struct SnowField {
    delay: Duration,
}

impl ChunkGenerator<DefaultTerrainVoxel> for SnowField {
    fn generate(&self, coord: IVec3, chunk: &mut Chunk<DefaultTerrainVoxel>) {
        if !self.delay.is_zero() {
            std::thread::sleep(self.delay);
        }
        if coord.y >= 0 {
            return;
        }
        for x in 0..CHUNK_SIZE {
            for y in 0..CHUNK_SIZE {
                for z in 0..CHUNK_SIZE {
                    chunk.set(x, y, z, DefaultTerrainVoxel::Snow);
                }
            }
        }
    }
}

/// Value that follows `flag` on the command line, if the flag is present.
fn flag_value(flag: &str) -> Option<String> {
    let args: Vec<String> = std::env::args().collect();
    args.windows(2).find(|w| w[0] == flag).map(|w| w[1].clone())
}

fn has_flag(flag: &str) -> bool {
    std::env::args().any(|arg| arg == flag)
}

fn main() -> AppExit {
    #[cfg(not(feature = "automation"))]
    if flag_value("--automation").is_some() {
        eprintln!("--automation needs the example built with `--features automation`");
        std::process::exit(2);
    }

    let delay_ms = flag_value("--generation-delay-ms").map_or(0, |ms| {
        ms.parse().unwrap_or_else(|_| {
            eprintln!("--generation-delay-ms needs a whole number, got '{ms}'");
            std::process::exit(2);
        })
    });

    let mut app = App::new();
    app.add_plugins(DefaultPlugins)
        .add_plugins(VoxelCorePlugin::<DefaultTerrainVoxel>::new())
        .add_plugins(GeneratorPlugin::<DefaultTerrainVoxel>::new())
        .insert_resource(GeneratorResource::<DefaultTerrainVoxel> {
            generator: Arc::new(SnowField {
                delay: Duration::from_millis(delay_ms),
            }),
        })
        .insert_resource(WorldConfig {
            load_distance: 96.0,
            unload_distance: 128.0,
            ..default()
        })
        .insert_resource(LoadingScreenLayout {
            heading: Some(LOADING_HEADING.to_string()),
            status_format: "{percent}% ({loaded}/{total} chunks)".to_string(),
            status_font_size: 18.0,
            bar_width: Val::Percent(30.0),
            bar_height: Val::Px(4.0),
            ..default()
        })
        .add_plugins(LoadingScreenPlugin)
        .add_plugins(VoxelHudPlugin)
        .add_systems(Startup, (setup, register_hud));

    if has_flag("--text-shadow") {
        app.insert_resource(UiTextShadow::default());
    }

    #[cfg(feature = "automation")]
    app.add_plugins(match flag_value("--automation") {
        Some(path) => AutomationPlugin::enabled(
            AutomationConfig::default()
                .with_script_file(&path)
                .unwrap_or_else(|error| {
                    eprintln!("{error}");
                    std::process::exit(2);
                }),
        ),
        None => AutomationPlugin::disabled(),
    });

    app.run()
}

fn setup(mut commands: Commands, mut viewer: ResMut<ViewerPosition>) {
    let eye = Vec3::new(0.0, 20.0, 0.0);
    // The camera does not move, so writing the viewer once is enough here.
    viewer.position = eye;
    // Steep enough that the snow fills the whole window.
    commands.spawn((
        Camera3d::default(),
        Transform::from_translation(eye).looking_at(Vec3::new(0.0, 0.0, -8.0), Vec3::Y),
    ));
    commands.spawn((
        DirectionalLight {
            illuminance: 12_000.0,
            ..default()
        },
        Transform::from_xyz(30.0, 100.0, 20.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
}

/// One text element in the middle of the screen, with a transparent panel so
/// the text sits directly on the terrain.
fn register_hud(
    mut registry: ResMut<HudRegistry>,
    mut values: ResMut<HudValueSet>,
    mut changed: MessageWriter<HudValueChanged>,
) {
    registry
        .register(
            HudElementDefinition::new(
                "sample.label",
                HudPresentation::Text(HudText::new("sample.label.value")),
            )
            .placement(HudPlacement::new(HudAnchor::Center))
            .style(HudStyleOverride {
                font_size: Some(24.0),
                background_color: Some([0.0, 0.0, 0.0, 0.0]),
                ..default()
            }),
        )
        .expect("sample.label is unique and valid");
    set_hud_value(
        "sample.label.value",
        "Sector 7 - 42 m",
        &mut values,
        &mut changed,
    );
}
