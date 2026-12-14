//! High-level world-space voxel accessors.
//!
//! This module provides the two primary entry points for **reading and writing
//! individual voxels by world-space position**.  It sits above the chunk-local
//! getter/setter API (e.g. `Chunk::get`, `Chunk::set`) and above the
//! chunk-coordinate helpers (`world_to_chunk_coord`, `world_to_local_coord`),
//! combining them into a single ergonomic call.
//!
//! # Relationship to chunk-local API
//!
//! When you know the exact chunk coordinate and local voxel index (e.g. inside
//! mining or placement logic that received a [`crate::world::raycast::RaycastHit`]),
//! prefer the chunk-local API — it avoids the coordinate conversion overhead.
//! Use this module when you only have a world-space `Vec3` and do not want to
//! manage chunk boundaries manually.
//!
//! # Examples
//!
//! ```no_run
//! # use bevy::prelude::*;
//! # use voxel_framework::world::{ChunkManager, ChunkModified};
//! # use voxel_framework::world::voxel_ops::{get_voxel_at, set_voxel_at};
//! # use voxel_framework::chunk::Chunk;
//! # use voxel_framework::voxel::DefaultVoxel;
//! # fn example(
//! #     manager: &ChunkManager,
//! #     chunks: &Query<&Chunk<DefaultVoxel>>,
//! #     mut_chunks: &mut Query<&mut Chunk<DefaultVoxel>>,
//! #     modified: &mut MessageWriter<ChunkModified>,
//! # ) {
//! let pos = Vec3::new(12.0, 64.0, 8.0);
//!
//! // Read
//! if let Some(voxel) = get_voxel_at(pos, manager, chunks) {
//!     println!("voxel at {pos}: {voxel:?}");
//! }
//!
//! // Write
//! let written = set_voxel_at(pos, DefaultVoxel::Stone, manager, mut_chunks, modified);
//! assert!(written, "chunk must be loaded for the write to succeed");
//! # }
//! ```

use bevy::prelude::*;

use crate::chunk::{CHUNK_SIZE, Chunk, ChunkCoord, world_to_chunk_coord, world_to_local_coord};
use crate::voxel::VoxelType;
use crate::world::ChunkModified;

use super::ChunkManager;

/// Read the voxel at a world-space position.
///
/// Converts `world_pos` to a chunk coordinate and a local voxel index, looks
/// up the chunk entity in `manager`, and returns the voxel stored at that
/// position.
///
/// # Parameters
///
/// - `world_pos` — World-space position anywhere inside the target voxel.
///   The function uses the **floor** of each component to determine the voxel
///   cell, so any point inside the voxel's unit cube maps to the same result.
/// - `manager` — Chunk registry used to find the entity for the enclosing chunk.
/// - `chunks` — Read query for chunk voxel data.
///
/// # Return value
///
/// `Some(V)` containing the voxel value at `world_pos`, or `None` when the
/// enclosing chunk is not currently loaded.
///
/// # Examples
///
/// ```no_run
/// # use bevy::prelude::*;
/// # use voxel_framework::world::{ChunkManager, voxel_ops::get_voxel_at};
/// # use voxel_framework::chunk::Chunk;
/// # use voxel_framework::voxel::DefaultVoxel;
/// # fn example(manager: &ChunkManager, chunks: &Query<&Chunk<DefaultVoxel>>) {
/// let pos = Vec3::new(8.0, 64.5, 4.0);
/// match get_voxel_at(pos, manager, chunks) {
///     Some(v) => println!("voxel: {v:?}"),
///     None    => println!("chunk not loaded"),
/// }
/// # }
/// ```
pub fn get_voxel_at<V: VoxelType>(
    world_pos: Vec3,
    manager: &ChunkManager,
    chunks: &Query<&Chunk<V>>,
) -> Option<V> {
    let coord: ChunkCoord = world_to_chunk_coord(world_pos);
    let entity = manager.get_entity(coord)?;
    let chunk = chunks.get(entity).ok()?;
    let (x, y, z) = world_to_local_coord(world_pos);
    Some(chunk.get(x, y, z))
}

/// Write a voxel at a world-space position.
///
/// The voxel cell is the one containing `world_pos`; the write goes through the one
/// edit path, [`edit_voxel`](super::edit_voxel): the chunk is marked dirty,
/// the exposed-face record is updated and [`crate::world::ChunkModified`] is
/// sent for the chunk and for the loaded neighbours whose border the voxel
/// touches.
///
/// # Parameters
///
/// - `world_pos` — World-space position inside the target voxel cell.
/// - `voxel` — The voxel value to write.
/// - `manager` — Chunk registry used to find the entity for the enclosing chunk.
/// - `chunks` — Mutable query for chunk voxel data.
/// - `modified` — Message writer for [`crate::world::ChunkModified`].
///
/// # Return value
///
/// `true` if the enclosing chunk is loaded, `false` otherwise. Writing the
/// voxel already stored there returns `true` and sends nothing.
///
/// # Examples
///
/// ```no_run
/// # use bevy::prelude::*;
/// # use voxel_framework::world::{ChunkManager, ChunkModified, voxel_ops::set_voxel_at};
/// # use voxel_framework::chunk::Chunk;
/// # use voxel_framework::voxel::DefaultVoxel;
/// # fn example(
/// #     manager: &ChunkManager,
/// #     mut chunks: &mut Query<&mut Chunk<DefaultVoxel>>,
/// #     mut modified: &mut MessageWriter<ChunkModified>,
/// # ) {
/// let pos = Vec3::new(8.0, 64.0, 4.0);
/// let ok = set_voxel_at(pos, DefaultVoxel::Stone, manager, &mut chunks, &mut modified);
/// if !ok { warn!("chunk at {pos} is not loaded"); }
/// # }
/// ```
pub fn set_voxel_at<V: VoxelType>(
    world_pos: Vec3,
    voxel: V,
    manager: &ChunkManager,
    chunks: &mut Query<&mut Chunk<V>>,
    modified: &mut MessageWriter<ChunkModified>,
) -> bool {
    let coord: ChunkCoord = world_to_chunk_coord(world_pos);
    let (x, y, z) = world_to_local_coord(world_pos);
    let world_voxel = coord * CHUNK_SIZE as i32 + IVec3::new(x as i32, y as i32, z as i32);
    super::edit_voxel(world_voxel, voxel, manager, chunks, modified).is_some()
}

/// Read the state byte of the voxel at a world-space position.
///
/// Returns `None` if the enclosing chunk is not loaded. Returns `0` for voxels
/// whose state has never been explicitly set (generator-filled voxels).
///
/// See [`crate::chunk::Chunk::get_state`] for the state-byte encoding.
pub fn get_state_at<V: VoxelType>(
    world_pos: Vec3,
    manager: &ChunkManager,
    chunks: &Query<&Chunk<V>>,
) -> Option<u8> {
    let coord: ChunkCoord = world_to_chunk_coord(world_pos);
    let entity = manager.get_entity(coord)?;
    let chunk = chunks.get(entity).ok()?;
    let (x, y, z) = world_to_local_coord(world_pos);
    Some(chunk.get_state(x, y, z))
}

/// Write the state byte of the voxel at a world-space position.
///
/// Does NOT emit a `ChunkModified` event — state changes do not affect
/// geometry, so remeshing is not triggered. Returns `true` on success, `false`
/// if the enclosing chunk is not loaded.
///
/// See [`crate::chunk::Chunk::set_state`] for the state-byte encoding.
pub fn set_state_at<V: VoxelType>(
    world_pos: Vec3,
    state: u8,
    manager: &ChunkManager,
    chunks: &mut Query<&mut Chunk<V>>,
) -> bool {
    let coord: ChunkCoord = world_to_chunk_coord(world_pos);
    let Some(entity) = manager.get_entity(coord) else {
        return false;
    };
    let Ok(mut chunk) = chunks.get_mut(entity) else {
        return false;
    };
    let (x, y, z) = world_to_local_coord(world_pos);
    chunk.set_state(x, y, z, state);
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chunk::CHUNK_SIZE;
    use crate::test_support::world_with_chunks;
    use crate::voxel::DefaultVoxel;
    use bevy::ecs::message::Messages;
    use bevy::ecs::system::SystemState;
    use bevy::ecs::world::World;

    /// Two empty chunks side by side across the x = 0 boundary.
    fn two_chunk_world() -> World {
        let mut world = world_with_chunks([
            (IVec3::new(-1, 0, 0), Chunk::<DefaultVoxel>::new()),
            (IVec3::ZERO, Chunk::<DefaultVoxel>::new()),
        ]);
        world.init_resource::<Messages<ChunkModified>>();
        world
    }

    fn set(world: &mut World, pos: Vec3, voxel: DefaultVoxel) -> bool {
        let mut state: SystemState<(
            Res<ChunkManager>,
            Query<&mut Chunk<DefaultVoxel>>,
            MessageWriter<ChunkModified>,
        )> = SystemState::new(world);
        let (manager, mut chunks, mut writer) = state.get_mut(world);
        let placed = set_voxel_at(pos, voxel, &manager, &mut chunks, &mut writer);
        state.apply(world);
        placed
    }

    fn get(world: &mut World, pos: Vec3) -> Option<DefaultVoxel> {
        let mut state: SystemState<(Res<ChunkManager>, Query<&Chunk<DefaultVoxel>>)> =
            SystemState::new(world);
        let (manager, chunks) = state.get(world);
        get_voxel_at(pos, &manager, &chunks)
    }

    fn modified(world: &World) -> Vec<ChunkModified> {
        world
            .resource::<Messages<ChunkModified>>()
            .iter_current_update_messages()
            .copied()
            .collect()
    }

    #[test]
    fn set_and_get_on_both_sides_of_the_x_boundary() {
        let mut world = two_chunk_world();

        assert!(set(
            &mut world,
            Vec3::new(-0.5, 0.5, 0.5),
            DefaultVoxel::Stone
        ));
        assert!(set(
            &mut world,
            Vec3::new(0.5, 0.5, 0.5),
            DefaultVoxel::IronOre
        ));

        assert_eq!(
            get(&mut world, Vec3::new(-0.5, 0.5, 0.5)),
            Some(DefaultVoxel::Stone)
        );
        assert_eq!(
            get(&mut world, Vec3::new(0.5, 0.5, 0.5)),
            Some(DefaultVoxel::IronOre)
        );
        assert_eq!(
            modified(&world),
            // Each write is at the x = 0 border, so it remeshes both chunks.
            vec![
                ChunkModified(IVec3::new(-1, 0, 0)),
                ChunkModified(IVec3::ZERO),
                ChunkModified(IVec3::ZERO),
                ChunkModified(IVec3::new(-1, 0, 0)),
            ]
        );
    }

    #[test]
    fn a_border_write_remeshes_the_loaded_neighbour() {
        let mut world = two_chunk_world();
        assert!(set(
            &mut world,
            Vec3::new(0.5, 8.5, 8.5),
            DefaultVoxel::Stone
        ));
        assert_eq!(
            modified(&world),
            vec![
                ChunkModified(IVec3::ZERO),
                ChunkModified(IVec3::new(-1, 0, 0))
            ]
        );
    }

    #[test]
    fn writing_the_stored_value_sends_nothing() {
        let mut world = two_chunk_world();
        assert!(set(&mut world, Vec3::new(8.5, 8.5, 8.5), DefaultVoxel::Air));
        assert!(modified(&world).is_empty());
    }

    #[test]
    fn negative_position_writes_last_local_cell_of_lower_chunk() {
        let mut world = two_chunk_world();
        assert!(set(
            &mut world,
            Vec3::new(-0.5, 0.5, 0.5),
            DefaultVoxel::Stone
        ));

        let manager = world.resource::<ChunkManager>();
        let entity = manager.get_entity(IVec3::new(-1, 0, 0)).unwrap();
        let chunk = world.entity(entity).get::<Chunk<DefaultVoxel>>().unwrap();
        assert_eq!(chunk.get(CHUNK_SIZE - 1, 0, 0), DefaultVoxel::Stone);
    }

    #[test]
    fn tiny_negative_offset_does_not_panic_and_hits_lower_chunk() {
        let mut world = two_chunk_world();
        assert!(set(
            &mut world,
            Vec3::new(-1e-7, 0.5, 0.5),
            DefaultVoxel::Stone
        ));
        assert_eq!(
            get(&mut world, Vec3::new(-0.5, 0.5, 0.5)),
            Some(DefaultVoxel::Stone)
        );
    }

    #[test]
    fn unloaded_chunk_returns_none_and_emits_nothing() {
        let mut world = two_chunk_world();
        let far = Vec3::new(100.0, 0.5, 0.5);

        assert_eq!(get(&mut world, far), None);
        assert!(!set(&mut world, far, DefaultVoxel::Stone));
        assert!(modified(&world).is_empty());
    }

    #[test]
    fn state_round_trips_across_chunks() {
        let mut world = two_chunk_world();
        let pos = Vec3::new(-15.5, 2.5, 7.5);

        let mut state: SystemState<(Res<ChunkManager>, Query<&mut Chunk<DefaultVoxel>>)> =
            SystemState::new(&mut world);
        let (manager, mut chunks) = state.get_mut(&mut world);
        assert!(set_state_at(pos, 42, &manager, &mut chunks));

        let mut state: SystemState<(Res<ChunkManager>, Query<&Chunk<DefaultVoxel>>)> =
            SystemState::new(&mut world);
        let (manager, chunks) = state.get(&world);
        assert_eq!(get_state_at(pos, &manager, &chunks), Some(42));
        assert_eq!(
            get_state_at(Vec3::new(50.0, 0.0, 0.0), &manager, &chunks),
            None
        );
    }
}
