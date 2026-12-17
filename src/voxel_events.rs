//! The messages written when a voxel is broken or placed.
//!
//! The `interaction` module writes them; drops and sound effects read them.
//! They live below all of those so that no gameplay module has to name
//! another one to react to a voxel change. They are re-exported at their
//! public paths, `voxel_framework::interaction` (and its `mining` /
//! `placement` modules).

use bevy::prelude::*;

/// Message fired once when a voxel's break time is fully elapsed.
///
/// Emitted by [`tick_mining`](crate::interaction::tick_mining) in the same
/// frame the voxel is destroyed. Systems that react to block destruction
/// (e.g. particle effects, inventory updates) should read this message.
#[derive(Message, Debug, Clone)]
pub struct VoxelBroken {
    /// Chunk-grid coordinate of the chunk that contained the broken voxel.
    pub chunk_coord: IVec3,
    /// Local voxel index `(x, y, z)` within the chunk.  Each component is in
    /// `[0, CHUNK_SIZE)`.
    pub local: (usize, usize, usize),
    /// World-space center of the broken voxel.
    pub world_pos: Vec3,
    /// Stable byte id of the voxel that was destroyed.
    ///
    /// Captured before the voxel is replaced with
    /// [`VoxelType::air`](crate::voxel::VoxelType::air), so content and drop
    /// systems can map the destroyed block to author-defined item drops
    /// without guessing from position.
    pub voxel_byte: u8,
}

/// Message fired once when a voxel is successfully placed.
///
/// Emitted by [`try_place_voxel`](crate::interaction::try_place_voxel) on the same frame the voxel is written.
/// Systems that react to new blocks (e.g. sound effects, achievement tracking)
/// should read this message.
#[derive(Message, Debug, Clone)]
pub struct VoxelPlaced {
    /// Chunk-grid coordinate of the chunk that received the new voxel.
    pub chunk_coord: IVec3,
    /// Local voxel index `(x, y, z)` within the chunk.  Each component is in
    /// `[0, CHUNK_SIZE)`.
    pub local: (usize, usize, usize),
    /// World-space center of the newly placed voxel.
    pub world_pos: Vec3,
    /// Integer face normal of the surface the block was placed against.
    ///
    /// Each component is `−1`, `0`, or `1`.  Use [`crate::chunk::face_to_state`]
    /// to convert this to a compact 3-bit state value.
    pub face_normal: IVec3,
}
