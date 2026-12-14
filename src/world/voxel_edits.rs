//! The one path for editing voxels of loaded chunks.
//!
//! An edit of a loaded chunk has four parts: write the voxel, mark the chunk
//! as having unsaved changes, update the record of faces uncovered by edits
//! (see [`Chunk::exposed_faces`]) and send [`ChunkModified`] so the chunk
//! and the neighbours whose border it touches are remeshed. The functions of
//! this module do all four in one call:
//!
//! - [`VoxelEdits`], a system parameter, for game systems;
//! - [`edit_voxel`] and [`edit_voxels`], pure functions for code that
//!   already holds the chunk registry, a `Query<&mut Chunk<V>>` and a
//!   `MessageWriter<ChunkModified>` (mining and placement use them).
//!
//! Voxels are addressed by **world-voxel coordinate**: the integer cell
//! `floor(world position)`, so voxel `(x, y, z)` covers the unit cube from
//! `(x, y, z)` to `(x + 1, y + 1, z + 1)`.
//!
//! [`Chunk::set`] writes a voxel without the other three parts. It is meant
//! for chunks that are not in the world yet (generators, construction); on
//! a loaded chunk it bypasses this path.
//!
//! # Example
//!
//! ```no_run
//! # use bevy::prelude::*;
//! # use voxel_framework::prelude::*;
//! fn dig_a_hole(mut edits: VoxelEdits<DefaultVoxel>) {
//!     // One voxel: returns the voxel that was there, or `None` when its
//!     // chunk is not loaded.
//!     edits.set(IVec3::new(4, 10, -2), DefaultVoxel::Air);
//!
//!     // A batch: each touched chunk is remeshed once.
//!     let changed = edits.set_many(
//!         (0..4).map(|y| (IVec3::new(4, 9 - y, -2), DefaultVoxel::Air)),
//!     );
//!     info!("{changed} voxels changed");
//! }
//! ```

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

use crate::chunk::{CHUNK_SIZE, Chunk};
use crate::voxel::VoxelType;

use super::exposed_faces::record_voxel_edit;
use super::{ChunkManager, ChunkModified};

/// System parameter that edits voxels of loaded chunks through the one edit
/// path: each changed voxel is written, its chunk is marked dirty (so it is
/// saved), the exposed-face record is updated and [`ChunkModified`] is sent
/// for its chunk and the loaded neighbours whose border it touches.
///
/// It holds `Res<ChunkManager>`, `Query<&mut Chunk<V>>` and
/// `MessageWriter<ChunkModified>`, so a system that uses it cannot also have
/// its own `Query<&mut Chunk<V>>`; read voxels with [`VoxelEdits::get`].
///
/// See the [module documentation](self) for an example.
#[derive(SystemParam)]
pub struct VoxelEdits<'w, 's, V: VoxelType> {
    manager: Res<'w, ChunkManager>,
    chunks: Query<'w, 's, &'static mut Chunk<V>>,
    modified: MessageWriter<'w, ChunkModified>,
}

impl<V: VoxelType> VoxelEdits<'_, '_, V> {
    /// The voxel at `world_voxel`, or `None` when its chunk is not loaded.
    pub fn get(&self, world_voxel: IVec3) -> Option<V> {
        let (coord, (x, y, z)) = split(world_voxel);
        let entity = self.manager.get_entity(coord)?;
        let chunk = self.chunks.get(entity).ok()?;
        Some(chunk.get(x, y, z))
    }

    /// Sets the voxel at `world_voxel`. See [`edit_voxel`].
    pub fn set(&mut self, world_voxel: IVec3, voxel: V) -> Option<V> {
        edit_voxel(
            world_voxel,
            voxel,
            &self.manager,
            &mut self.chunks,
            &mut self.modified,
        )
    }

    /// Sets many voxels at once. See [`edit_voxels`].
    pub fn set_many(&mut self, edits: impl IntoIterator<Item = (IVec3, V)>) -> usize {
        edit_voxels(edits, &self.manager, &mut self.chunks, &mut self.modified)
    }
}

/// Sets the voxel at `world_voxel` through the one edit path.
///
/// When the stored voxel differs from `voxel`, writes it, marks the chunk
/// dirty, updates the exposed-face record and sends [`ChunkModified`] for the
/// chunk and for every loaded neighbour chunk whose border the voxel touches
/// (or whose exposed-face record changed).
///
/// Returns the voxel that was stored, or `None` when the chunk is not
/// loaded. Writing the value already stored changes nothing and sends
/// nothing.
pub fn edit_voxel<V: VoxelType>(
    world_voxel: IVec3,
    voxel: V,
    manager: &ChunkManager,
    chunks: &mut Query<&mut Chunk<V>>,
    modified: &mut MessageWriter<ChunkModified>,
) -> Option<V> {
    let mut touched = Vec::new();
    let old = apply(world_voxel, voxel, manager, chunks, &mut touched);
    flush(&touched, modified);
    old
}

/// Sets many voxels through the one edit path, as [`edit_voxel`] does for
/// each, and sends one [`ChunkModified`] per touched chunk for the whole
/// batch. Voxels in chunks that are not loaded are skipped.
///
/// Returns how many voxels changed.
pub fn edit_voxels<V: VoxelType>(
    edits: impl IntoIterator<Item = (IVec3, V)>,
    manager: &ChunkManager,
    chunks: &mut Query<&mut Chunk<V>>,
    modified: &mut MessageWriter<ChunkModified>,
) -> usize {
    let mut touched = Vec::new();
    let mut changed = 0;
    for (world_voxel, voxel) in edits {
        if apply(world_voxel, voxel, manager, chunks, &mut touched).is_some_and(|old| old != voxel)
        {
            changed += 1;
        }
    }
    flush(&touched, modified);
    changed
}

/// The edit of one voxel, without sending messages: the chunks to remesh
/// are added to `touched`, each once, in a deterministic order.
fn apply<V: VoxelType>(
    world_voxel: IVec3,
    voxel: V,
    manager: &ChunkManager,
    chunks: &mut Query<&mut Chunk<V>>,
    touched: &mut Vec<IVec3>,
) -> Option<V> {
    let (coord, local) = split(world_voxel);
    let entity = manager.get_entity(coord)?;
    let mut chunk = chunks.get_mut(entity).ok()?;
    let old = chunk.get(local.0, local.1, local.2);
    if old == voxel {
        return Some(old);
    }
    chunk.set(local.0, local.1, local.2, voxel);
    push_once(touched, coord);
    record_voxel_edit(coord, local, old, voxel, manager, chunks, touched);
    for neighbour in border_neighbours(coord, local) {
        if manager.get_entity(neighbour).is_some() {
            push_once(touched, neighbour);
        }
    }
    Some(old)
}

fn push_once(touched: &mut Vec<IVec3>, coord: IVec3) {
    if !touched.contains(&coord) {
        touched.push(coord);
    }
}

fn flush(touched: &[IVec3], modified: &mut MessageWriter<ChunkModified>) {
    for &coord in touched {
        modified.write(ChunkModified(coord));
    }
}

/// The chunks whose border faces the voxel at `local` touches: their meshes
/// cull or show faces against it.
fn border_neighbours(
    coord: IVec3,
    (x, y, z): (usize, usize, usize),
) -> impl Iterator<Item = IVec3> {
    let last = CHUNK_SIZE - 1;
    [
        (x == 0, IVec3::NEG_X),
        (x == last, IVec3::X),
        (y == 0, IVec3::NEG_Y),
        (y == last, IVec3::Y),
        (z == 0, IVec3::NEG_Z),
        (z == last, IVec3::Z),
    ]
    .into_iter()
    .filter_map(move |(touches, dir)| touches.then_some(coord + dir))
}

/// Splits a world-voxel coordinate into its chunk coordinate and local index.
pub(crate) fn split(world_voxel: IVec3) -> (IVec3, (usize, usize, usize)) {
    let size = CHUNK_SIZE as i32;
    let local = world_voxel.rem_euclid(IVec3::splat(size));
    (
        world_voxel.div_euclid(IVec3::splat(size)),
        (local.x as usize, local.y as usize, local.z as usize),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::world_with_chunks;
    use crate::voxel::DefaultVoxel;
    use bevy::ecs::message::Messages;
    use bevy::ecs::system::SystemState;

    const ROCK: DefaultVoxel = DefaultVoxel::Stone;
    const AIR: DefaultVoxel = DefaultVoxel::Air;
    const LEFT: IVec3 = IVec3::new(-1, 0, 0);

    /// Two clean chunks side by side across x = 0, each with a rock floor
    /// five voxels deep.
    fn floor_world() -> World {
        let floor = || {
            let mut chunk = Chunk::<DefaultVoxel>::new();
            for x in 0..CHUNK_SIZE {
                for y in 0..5 {
                    for z in 0..CHUNK_SIZE {
                        chunk.set(x, y, z, ROCK);
                    }
                }
            }
            chunk.mark_clean();
            chunk
        };
        let mut world = world_with_chunks([(LEFT, floor()), (IVec3::ZERO, floor())]);
        world.init_resource::<Messages<ChunkModified>>();
        world
    }

    fn with_edits<R>(world: &mut World, f: impl FnOnce(&mut VoxelEdits<DefaultVoxel>) -> R) -> R {
        let mut state: SystemState<VoxelEdits<DefaultVoxel>> = SystemState::new(world);
        let mut edits = state.get_mut(world);
        let result = f(&mut edits);
        state.apply(world);
        result
    }

    fn chunk(world: &World, coord: IVec3) -> &Chunk<DefaultVoxel> {
        let entity = world.resource::<ChunkManager>().get_entity(coord).unwrap();
        world.entity(entity).get::<Chunk<DefaultVoxel>>().unwrap()
    }

    fn modified(world: &World) -> Vec<IVec3> {
        world
            .resource::<Messages<ChunkModified>>()
            .iter_current_update_messages()
            .map(|m| m.0)
            .collect()
    }

    #[test]
    fn a_write_is_remeshed_saved_and_recorded() {
        let mut world = floor_world();
        let old = with_edits(&mut world, |e| e.set(IVec3::new(8, 4, 8), AIR));

        assert_eq!(old, Some(ROCK));
        let chunk = chunk(&world, IVec3::ZERO);
        assert_eq!(chunk.get(8, 4, 8), AIR);
        assert!(chunk.is_dirty());
        assert_eq!(chunk.exposed_faces(8, 3, 8), 1 << 0, "+Y face below");
        assert_eq!(modified(&world), vec![IVec3::ZERO]);
        assert!(!self::chunk(&world, LEFT).is_dirty());
    }

    #[test]
    fn a_border_voxel_remeshes_the_loaded_neighbour() {
        let mut world = floor_world();
        with_edits(&mut world, |e| e.set(IVec3::new(0, 4, 8), AIR));

        // The neighbour across x = 0 is loaded; the ones below and beside
        // on other axes are not, and the voxel is not on those borders.
        assert_eq!(modified(&world), vec![IVec3::ZERO, LEFT]);
        assert!(chunk(&world, LEFT).is_dirty(), "its face was recorded");
    }

    #[test]
    fn a_border_fill_remeshes_the_neighbour_without_a_record() {
        let mut world = floor_world();
        // Above the floor: nothing to record, the neighbour still remeshes.
        with_edits(&mut world, |e| e.set(IVec3::new(-1, 10, 8), ROCK));
        assert_eq!(modified(&world), vec![LEFT, IVec3::ZERO]);
        assert!(!chunk(&world, IVec3::ZERO).is_dirty());
    }

    #[test]
    fn writing_the_stored_value_changes_nothing() {
        let mut world = floor_world();
        let old = with_edits(&mut world, |e| e.set(IVec3::new(8, 2, 8), ROCK));

        assert_eq!(old, Some(ROCK));
        assert!(!chunk(&world, IVec3::ZERO).is_dirty());
        assert!(modified(&world).is_empty());
    }

    #[test]
    fn an_unloaded_chunk_is_skipped() {
        let mut world = floor_world();
        let far = IVec3::new(100, 4, 8);
        assert_eq!(with_edits(&mut world, |e| e.set(far, AIR)), None);
        assert_eq!(with_edits(&mut world, |e| e.get(far)), None);
        assert!(modified(&world).is_empty());
    }

    #[test]
    fn a_batch_notifies_each_chunk_once() {
        let mut world = floor_world();
        let changed = with_edits(&mut world, |e| {
            e.set_many((3..13).map(|x| (IVec3::new(x, 4, 8), AIR)))
        });

        assert_eq!(changed, 10);
        assert_eq!(modified(&world), vec![IVec3::ZERO]);
    }

    #[test]
    fn a_batch_counts_only_changed_and_loaded_voxels() {
        let mut world = floor_world();
        let changed = with_edits(&mut world, |e| {
            e.set_many([
                (IVec3::new(-8, 4, 8), AIR),  // left chunk, changes
                (IVec3::new(8, 2, 8), ROCK),  // already rock
                (IVec3::new(100, 4, 8), AIR), // not loaded
                (IVec3::new(-7, 4, 8), AIR),  // left chunk again
            ])
        });

        assert_eq!(changed, 2);
        assert_eq!(modified(&world), vec![LEFT]);
        assert_eq!(
            with_edits(&mut world, |e| e.get(IVec3::new(-7, 4, 8))),
            Some(AIR)
        );
    }

    #[test]
    fn the_pure_function_is_the_same_path() {
        let mut world = floor_world();
        let mut state: SystemState<(
            Res<ChunkManager>,
            Query<&mut Chunk<DefaultVoxel>>,
            MessageWriter<ChunkModified>,
        )> = SystemState::new(&mut world);
        let (manager, mut chunks, mut writer) = state.get_mut(&mut world);
        let old = edit_voxel(
            IVec3::new(-1, 4, 0),
            AIR,
            &manager,
            &mut chunks,
            &mut writer,
        );
        state.apply(&mut world);

        assert_eq!(old, Some(ROCK));
        assert!(chunk(&world, LEFT).is_dirty());
        assert_eq!(modified(&world), vec![LEFT, IVec3::ZERO]);
    }

    #[test]
    fn split_handles_negative_coordinates() {
        assert_eq!(
            split(IVec3::new(-1, 0, 17)),
            (IVec3::new(-1, 0, 1), (15, 0, 1))
        );
    }
}
