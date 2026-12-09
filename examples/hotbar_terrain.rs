//! Hotbar icons next to the terrain of the same voxels.
//!
//! A flat wall with one column per `DefaultVoxel` faces the camera, and the
//! hotbar below it holds one item per voxel, each registered with
//! `ItemIconPalette::register_voxel`. Icon and terrain read the same
//! `VoxelType::color`, so they can be compared side by side.
//!
//! Run with:
//!   cargo run --example hotbar_terrain
//!
//! What reaches the screen also depends on the scene, not only on the color:
//!
//! - by default the wall uses the shared chunk material, lit by one
//!   directional light, as a game would draw it;
//! - `--unlit` registers an unlit white material for the terrain, so its
//!   pixels are the voxel color itself;
//! - `--no-tonemapping` turns the camera's tonemapping off. Bevy tonemaps the
//!   3D scene, not the UI drawn after it.
//!
//! With `--unlit --no-tonemapping` an icon and its terrain column show the
//! same pixel value.
//!
//! Built with `--features automation`, `--automation <script.json>` runs the
//! steps in the file and exits, for example
//! `examples/automation/hotbar_terrain.json`.

use std::sync::Arc;

use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::prelude::*;
use voxel_framework::prelude::*;

/// The wall's columns, left to right, with the item whose icon samples each.
const COLUMNS: [(DefaultVoxel, DefaultItem); 4] = [
    (DefaultVoxel::Rock, DefaultItem::RockFragment),
    (DefaultVoxel::IronOre, DefaultItem::IronOre),
    (DefaultVoxel::SiliconCrystal, DefaultItem::Crystal),
    (DefaultVoxel::RareMineral, DefaultItem::RareMineral),
];

/// Width of each column, in voxels. Four columns fill one chunk.
const COLUMN_WIDTH: i32 = 4;

/// A one-voxel-thick wall at world z = -1, from x = 0 to 15 and y = 0 to 15.
struct Wall;

impl ChunkGenerator<DefaultVoxel> for Wall {
    fn generate(&self, coord: IVec3, chunk: &mut Chunk<DefaultVoxel>) {
        if coord != IVec3::new(0, 0, -1) {
            return;
        }
        for x in 0..CHUNK_SIZE {
            let voxel = COLUMNS[x / COLUMN_WIDTH as usize].0;
            for y in 0..CHUNK_SIZE {
                chunk.set(x, y, CHUNK_SIZE - 1, voxel);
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

    let mut app = App::new();
    app.add_plugins(DefaultPlugins.set(WindowPlugin {
        primary_window: Some(Window {
            title: "Hotbar icons and terrain".into(),
            resolution: (1280, 720).into(),
            ..default()
        }),
        ..default()
    }))
    .insert_resource(ClearColor(Color::srgb(0.035, 0.045, 0.065)))
    .insert_resource(HotbarState::new(9))
    .add_plugins(VoxelCorePlugin::<DefaultVoxel>::new())
    .add_plugins(GeneratorPlugin::<DefaultVoxel>::new())
    .insert_resource(GeneratorResource::<DefaultVoxel> {
        generator: Arc::new(Wall),
    })
    .add_plugins((
        HotbarPlugin,
        HotbarUiPlugin,
        HotbarContentPlugin::<DefaultItem>::new(),
    ))
    .add_systems(Startup, setup);

    if has_flag("--unlit") {
        app.add_systems(Startup, register_unlit_terrain);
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

/// White and unlit: the terrain's pixels are its vertex colors, which are
/// the voxel colors converted to linear.
fn register_unlit_terrain(
    mut terrain: ResMut<TerrainMaterials>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    terrain.register(
        TerrainMaterialId::DEFAULT,
        materials.add(StandardMaterial {
            base_color: Color::WHITE,
            unlit: true,
            ..default()
        }),
    );
}

fn setup(
    mut commands: Commands,
    mut viewer: ResMut<ViewerPosition>,
    mut icons: ResMut<ItemIconPalette<DefaultItem>>,
) {
    // Straight in front of the wall, so every face has the same light.
    let eye = Vec3::new(8.0, 6.0, 14.0);
    // The camera does not move, so writing the viewer once is enough here.
    viewer.position = eye;
    let tonemapping = if has_flag("--no-tonemapping") {
        Tonemapping::None
    } else {
        Tonemapping::default()
    };
    commands.spawn((
        Camera3d::default(),
        tonemapping,
        Transform::from_translation(eye).looking_at(Vec3::new(8.0, 6.0, -1.0), Vec3::Y),
    ));
    commands.spawn((
        DirectionalLight {
            illuminance: 8_000.0,
            ..default()
        },
        Transform::from_xyz(8.0, 6.0, 30.0).looking_at(Vec3::new(8.0, 6.0, -1.0), Vec3::Y),
    ));

    let mut container = ContainerComponent::<DefaultItem>::new(9);
    for (slot, (voxel, item)) in COLUMNS.into_iter().enumerate() {
        icons.register_voxel(item, voxel);
        container.0.slots[slot] = Some(InventorySlot { item, count: 1 });
    }
    commands.spawn((PrimaryContainer, container));
}
