//! Terrain materials: one rendering material per voxel type.
//!
//! The palette has two voxel types. `Rock` keeps the shared chunk material.
//! `Crystal` names a material of its own, and the game registers a glowing
//! `StandardMaterial` for it in `TerrainMaterials`. The mesher puts the
//! crystal faces of every chunk in a separate mesh drawn with that material.
//!
//! Run with:
//!   cargo run --example terrain_materials
//!
//! `--chamfer <width>` also cuts the outward edges of the voxels, for example
//! `--chamfer 0.2`.
//!
//! Built with `--features automation`, `--automation <script.json>` runs the
//! steps in the file and exits.

use std::sync::Arc;

use bevy::prelude::*;
use voxel_framework::prelude::*;

/// The material of [`DemoVoxel::Crystal`]. The number means nothing to the
/// framework; it only has to match between the voxel type and the registry.
const CRYSTAL_MATERIAL: TerrainMaterialId = TerrainMaterialId(1);

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
enum DemoVoxel {
    #[default]
    Air,
    Rock,
    Crystal,
}

impl VoxelType for DemoVoxel {
    fn name(&self) -> &'static str {
        match self {
            Self::Air => "air",
            Self::Rock => "rock",
            Self::Crystal => "crystal",
        }
    }

    fn is_solid(&self) -> bool {
        !matches!(self, Self::Air)
    }

    fn color(&self) -> [f32; 4] {
        match self {
            Self::Air => [0.0; 4],
            Self::Rock => [0.45, 0.42, 0.40, 1.0],
            // Vertex color multiplies the material's base color; white leaves
            // the crystal material as registered.
            Self::Crystal => [1.0, 1.0, 1.0, 1.0],
        }
    }

    fn to_byte(&self) -> u8 {
        *self as u8
    }

    fn from_byte(byte: u8) -> Self {
        match byte {
            1 => Self::Rock,
            2 => Self::Crystal,
            _ => Self::Air,
        }
    }

    fn material(&self) -> TerrainMaterialId {
        match self {
            Self::Crystal => CRYSTAL_MATERIAL,
            _ => TerrainMaterialId::DEFAULT,
        }
    }
}

/// A rock ball with bands of crystal.
struct BandedBall;

impl ChunkGenerator<DemoVoxel> for BandedBall {
    fn generate(&self, coord: IVec3, chunk: &mut Chunk<DemoVoxel>) {
        const RADIUS: f32 = 22.0;
        let origin = coord * CHUNK_SIZE as i32;
        for x in 0..CHUNK_SIZE {
            for y in 0..CHUNK_SIZE {
                for z in 0..CHUNK_SIZE {
                    let world = origin + IVec3::new(x as i32, y as i32, z as i32);
                    if world.as_vec3().length() > RADIUS {
                        continue;
                    }
                    let voxel = if world.y.rem_euclid(8) < 2 {
                        DemoVoxel::Crystal
                    } else {
                        DemoVoxel::Rock
                    };
                    chunk.set(x, y, z, voxel);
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

fn main() -> AppExit {
    #[cfg(not(feature = "automation"))]
    if flag_value("--automation").is_some() {
        eprintln!("--automation needs the example built with `--features automation`");
        std::process::exit(2);
    }

    let mut app = App::new();
    app.add_plugins(DefaultPlugins)
        .add_plugins(VoxelCorePlugin::<DemoVoxel>::new())
        .add_plugins(GeneratorPlugin::<DemoVoxel>::new())
        .insert_resource(GeneratorResource::<DemoVoxel> {
            generator: Arc::new(BandedBall),
        })
        .add_systems(Startup, (setup, register_terrain_materials));

    if let Some(width) = flag_value("--chamfer") {
        let width = width.parse().unwrap_or_else(|_| {
            eprintln!("--chamfer needs a number, got '{width}'");
            std::process::exit(2);
        });
        app.insert_resource(MeshConfig {
            edge_chamfer: Some(width),
        });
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

/// The game decides what a material is. Here: a smooth, glowing surface.
fn register_terrain_materials(
    mut terrain: ResMut<TerrainMaterials>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    terrain.register(
        CRYSTAL_MATERIAL,
        materials.add(StandardMaterial {
            base_color: Color::srgb(0.2, 0.8, 1.0),
            emissive: LinearRgba::rgb(0.0, 0.6, 1.2),
            perceptual_roughness: 0.15,
            ..default()
        }),
    );
}

fn setup(mut commands: Commands, mut viewer: ResMut<ViewerPosition>) {
    let eye = Vec3::new(18.0, 16.0, 30.0);
    // The camera does not move, so writing the viewer once is enough here.
    viewer.position = eye;
    commands.spawn((
        Camera3d::default(),
        Transform::from_translation(eye).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    commands.spawn((
        DirectionalLight {
            illuminance: 12_000.0,
            ..default()
        },
        Transform::from_xyz(60.0, 100.0, 40.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
}
