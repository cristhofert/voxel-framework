//! Interaction rules: mining, placement and the mining overlay.
//!
//! These are Gameplay pieces built on the Engine world (`world`): they read
//! voxels through [`ChunkManager`](crate::world::ChunkManager), aim with
//! [`raycast`](crate::world::raycast()) and the fixed
//! [`INTERACTION_REACH`](crate::world::INTERACTION_REACH), and edit voxels
//! through the one edit path, [`edit_voxel`](crate::world::edit_voxel). The built-in
//! input adapters read the held item from `items` and the mining data from the
//! registries of `content`.
//!
//! | Module | Main types |
//! |---|---|
//! | [`mining`] | [`MiningPlugin`], [`MiningState`], [`tick_mining`], [`stop_mining`], [`VoxelBroken`] |
//! | [`placement`] | [`PlacementPlugin`], [`PlacementState`], [`try_place_voxel`], [`tick_placement`], [`VoxelPlaced`] |
//! | [`mining_overlay`] | [`MiningOverlayPlugin`], the crack overlay drawn on the voxel being mined |

pub mod mining;
pub mod mining_overlay;
pub mod placement;

#[cfg(feature = "items")]
pub use mining::MiningInputPlugin;
pub use mining::{
    AreaMiningConfig, AreaMiningPlugin, MiningConfig, MiningPlugin, MiningProgress, MiningState,
    VoxelBroken, mining_input_system, stop_mining, tick_mining,
};
pub use mining_overlay::{
    MiningOverlay, MiningOverlayConfig, MiningOverlayPlugin, MiningOverlayStage,
    MiningOverlaySystems, mining_overlay_stage, mining_overlay_transform, update_mining_overlay,
};
pub use placement::{
    PlacementConfig, PlacementPlugin, PlacementState, VoxelPlaced, tick_placement, try_place_voxel,
};
#[cfg(feature = "items")]
pub use placement::{PlacementInputPlugin, placement_input_system};
