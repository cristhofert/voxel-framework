//! Item system — inventory, drop tables, hotbar, and persistence.
//!
//! This module provides the complete lifecycle of collectible items: they are
//! spawned as world entities when voxels break, attracted to the player through
//! a magnet system, inserted into a slot-based inventory, displayed on a hotbar,
//! and finally saved to disk between sessions.
//!
//! # Core abstraction
//!
//! [`ItemType`] is the item counterpart of
//! [`VoxelType`](crate::voxel::VoxelType): implement it for any
//! `Copy + Hash + Default` enum to make that enum usable everywhere in the item
//! pipeline.  The framework ships [`DefaultItem`] as a ready-made implementation
//! covering common mineral pickups.
//!
//! # Module overview
//!
//! | Sub-module | Key types | Responsibility |
//! |---|---|---|
//! | [`drop_visuals`] | [`DropVisualPlugin`] | Optional shared, item-colored cube presentation |
//! | [`drops`] | [`DroppedItem`], [`DropsPlugin`] | Spawn item entities on [`crate::interaction::VoxelBroken`]; magnet + pickup |
//! | [`inventory`] | [`Inventory`], [`InventorySlot`], [`ItemPickedUp`] | Slot-based storage resource |
//! | [`hotbar`] | [`HotbarState`], [`HotbarSelectionChanged`], [`HotbarPlugin`] | Selection state and keyboard/scroll input |
//! | [`persistence`] | [`save_inventory`], [`load_inventory`] | JSON serialisation to/from disk |
//!
//! # Relationship to the voxel system
//!
//! Drops fire in response to [`crate::interaction::VoxelBroken`] messages emitted by
//! the mining subsystem.  [`DropsPlugin`] subscribes to those messages and
//! rolls the drops of the broken voxel's block from
//! [`crate::content::BlockDropRegistry`] to decide which items — and how
//! many — to spawn. It is not part of [`crate::VoxelPlugin`]; game code adds
//! it explicitly alongside [`crate::generator::GeneratorPlugin`].
//!
//! # Usage pattern
//!
//! ```rust,no_run
//! use bevy::prelude::*;
//! use voxel_framework::{VoxelPlugin, prelude::*};
//! use voxel_framework::items::{DefaultItem, DropsPlugin, ItemCollector};
//!
//! fn main() {
//!     App::new()
//!         // Core framework (includes HotbarPlugin automatically).
//!         .add_plugins(VoxelPlugin::<DefaultVoxel>::new())
//!         // Drop system — must be added by game code because it is generic.
//!         .add_plugins(VoxelContentPlugin::<DefaultVoxel>::new())
//!         .add_plugins(DropsPlugin::<DefaultVoxel, DefaultItem>::new())
//!         .add_systems(Startup, setup)
//!         .run();
//! }
//!
//! fn setup(
//!     mut blocks: ResMut<BlockRegistry<DefaultVoxel>>,
//!     mut drops: ResMut<BlockDropRegistry<DefaultItem>>,
//!     mut commands: Commands,
//! ) {
//!     // Register which items each block drops when broken.
//!     blocks.register(BlockDefinition::new("rock", DefaultVoxel::Rock)).unwrap();
//!     blocks.register(BlockDefinition::new("iron_ore", DefaultVoxel::IronOre)).unwrap();
//!     drops.register_drop(
//!         "rock",
//!         BlockDropDefinition::new(DefaultItem::RockFragment, DropCount::range(1, 3)),
//!     );
//!     drops.register_drop(
//!         "iron_ore",
//!         BlockDropDefinition::new(DefaultItem::IronOre, DropCount::range(1, 2)),
//!     );
//!
//!     // Mark the player entity so the magnet system knows where to attract items.
//!     // (In practice the player entity is spawned by `voxel_framework::player::spawn_player`
//!     // and `ItemCollector` is attached to it via a separate startup system.)
//!     commands.spawn(ItemCollector);
//! }
//! ```

pub mod death_drops;
pub mod drop_visuals;
pub mod drops;
pub mod hotbar;
pub mod inventory;
pub mod persistence;

pub use death_drops::*;
pub use drop_visuals::*;
pub use drops::*;
pub use hotbar::*;
pub use inventory::*;
pub use persistence::*;
