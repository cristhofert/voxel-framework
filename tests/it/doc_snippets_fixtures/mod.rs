//! The example types, systems and values that the docs use without defining
//! them, so `tests/it/doc_snippets.rs` can compile the snippets that name them.
//!
//! A snippet that defines one of these names itself (the README defines
//! `MyVoxel` and `MyGenerator`) uses its own definition: items declared
//! inside a function shadow these.

#![allow(dead_code, non_upper_case_globals)]

use bevy::prelude::*;
use voxel_framework::chunk::Chunk;
use voxel_framework::generator::ChunkGenerator;
use voxel_framework::prelude::*;

/// A game's own voxel palette.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum MyVoxel {
    #[default]
    Air,
    Dirt,
    Stone,
    Metal,
    Ice,
    Crystal,
}

impl VoxelType for MyVoxel {
    fn name(&self) -> &'static str {
        "my_voxel"
    }

    fn is_solid(&self) -> bool {
        *self != MyVoxel::Air
    }

    fn color(&self) -> [f32; 4] {
        [1.0; 4]
    }

    fn to_byte(&self) -> u8 {
        *self as u8
    }

    fn from_byte(byte: u8) -> Self {
        match byte {
            1 => MyVoxel::Dirt,
            2 => MyVoxel::Stone,
            3 => MyVoxel::Metal,
            4 => MyVoxel::Ice,
            5 => MyVoxel::Crystal,
            _ => MyVoxel::Air,
        }
    }
}

/// A game's own item type.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum MyItem {
    #[default]
    Empty,
    Ore,
    Pickaxe,
    IronPickaxe,
    Dirt,
}

impl ItemType for MyItem {
    fn name(&self) -> &'static str {
        "my_item"
    }

    fn color(&self) -> [f32; 4] {
        [1.0; 4]
    }

    fn to_byte(&self) -> u8 {
        *self as u8
    }

    fn from_byte(byte: u8) -> Self {
        match byte {
            1 => MyItem::Ore,
            2 => MyItem::Pickaxe,
            3 => MyItem::IronPickaxe,
            4 => MyItem::Dirt,
            _ => MyItem::Empty,
        }
    }
}

/// A game's own mob marker.
#[derive(Component)]
pub struct MyMob;

/// A game's own state.
#[derive(States, Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum MyState {
    #[default]
    Playing,
    Menu,
}

/// A game's own generator.
pub struct MyGenerator;

impl ChunkGenerator<MyVoxel> for MyGenerator {
    fn generate(&self, _coord: IVec3, _chunk: &mut Chunk<MyVoxel>) {}
}

/// Systems a snippet schedules without showing them.
pub fn register_hud() {}
pub fn publish_values() {}
pub fn publish_hud_values() {}
pub fn my_gameplay_system() {}

/// The voxel a game's raycast hit, as the mining and placement snippets use
/// it inside their systems.
pub const target_chunk: IVec3 = IVec3::ZERO;
pub const target_local: (usize, usize, usize) = (0, 0, 0);
pub const face_normal: IVec3 = IVec3::Y;
