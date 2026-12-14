//! Drops of broken voxels, world-entity lifecycle, and magnet pickup systems.
//!
//! When a voxel is destroyed the mining subsystem emits a
//! [`crate::interaction::VoxelBroken`] message.  This module listens to that message
//! and drives the full item-drop pipeline:
//!
//! 1. **Spawn** — `spawn_drops_system` looks the broken voxel up in
//!    [`crate::content::BlockRegistry`], rolls the drops of its block from
//!    [`crate::content::BlockDropRegistry`] and spawns a [`DroppedItem`]
//!    entity for each at the broken voxel's world position. A voxel without
//!    a block definition, or a block without drops, drops nothing.
//! 2. **Attract** — `magnet_system` applies a configurable acceleration toward
//!    any entity tagged with [`ItemCollector`] once the item is within
//!    [`MagnetConfig::radius`] world units.
//! 3. **Collect** — when the item reaches within 0.5 units of the collector,
//!    `magnet_system` calls [`crate::items::inventory::Inventory::add`], emits
//!    [`crate::items::inventory::ItemPickedUp`] only for accepted items, and
//!    retains the unaccepted remainder. It despawns the entity only when empty.
//!    A full inventory leaves the drop available and emits no pickup message.
//! 4. **Expire** — items that are never collected despawn automatically after
//!    their [`DroppedItem::lifetime`] reaches zero (default 60 seconds).
//!
//! # Plugin registration
//!
//! [`DropsPlugin`] is intentionally **not** bundled inside
//! [`crate::VoxelPlugin`] because it is generic over the voxel and item
//! types. Add it explicitly in game code, alongside
//! [`crate::generator::GeneratorPlugin`]:
//!
//! ```rust,no_run
//! use bevy::prelude::*;
//! use voxel_framework::items::{DefaultItem, DropsPlugin};
//! use voxel_framework::voxel::DefaultTerrainVoxel;
//!
//! App::new().add_plugins(DropsPlugin::<DefaultTerrainVoxel, DefaultItem>::new());
//! ```

use std::marker::PhantomData;

use bevy::prelude::*;

use crate::content::{BlockDropRegistry, BlockRegistry};
use crate::interaction::VoxelBroken;
use crate::voxel::VoxelType;

use super::inventory::{ItemPickedUp, ItemType, PlayerInventory};
use crate::audio::{SfxEvent, SfxRequest};

// ─── MagnetConfig ─────────────────────────────────────────────────────────────

/// Configuration for the magnetic item-attraction system.
///
/// This resource is inserted by [`DropsPlugin`] with [`Default`] values and
/// can be overwritten after plugin registration to tune pickup feel.
///
/// # Examples
///
/// ```rust,no_run
/// use bevy::prelude::*;
/// use voxel_framework::items::MagnetConfig;
///
/// fn setup(mut config: ResMut<MagnetConfig>) {
///     config.radius = 8.0;
///     config.force  = 16.0;
/// }
/// ```
#[derive(Resource, Debug, Clone)]
pub struct MagnetConfig {
    /// Distance (in world units) within which [`DroppedItem`] entities are
    /// attracted toward the [`ItemCollector`].
    ///
    /// Items outside this radius are neither attracted nor collected.
    /// Default: `4.0`.
    pub radius: f32,
    /// Acceleration magnitude applied toward the collector each second
    /// (world units/sec²).
    ///
    /// Higher values make items snap to the player faster.  Default: `8.0`.
    pub force: f32,
}

impl Default for MagnetConfig {
    fn default() -> Self {
        Self {
            radius: 4.0,
            force: 8.0,
        }
    }
}

// ─── Components ───────────────────────────────────────────────────────────────

/// Velocity of an ordinary drop when it appears: a small upward bounce.
pub const DROP_SPAWN_VELOCITY: Vec3 = Vec3::new(0.0, 2.0, 0.0);

/// Seconds an ordinary drop stays in the world before it is despawned, unless
/// the game inserted a [`DropLifetime`].
pub const DROP_LIFETIME_SECS: f32 = 60.0;

/// How long the drops made by the framework stay in the world.
///
/// No plugin inserts it. While it is absent, a drop lasts
/// [`DROP_LIFETIME_SECS`] and the drops of a death last
/// [`DeathDropsConfig::lifetime`](crate::items::DeathDropsConfig::lifetime).
/// While it exists, every drop the framework makes lasts `secs`, whatever
/// left it in the world: a broken voxel, [`spawn_dropped_item`], or a death
/// with [`DeathDropsPlugin`](crate::items::DeathDropsPlugin), whose own
/// `lifetime` is then not used.
///
/// The value is read when a drop appears. Inserting, changing or removing
/// the resource applies to later drops; a drop already in the world keeps the
/// time it has left. A value of zero or less makes a drop disappear the first
/// time the drops are updated after it appears, whatever time has passed and
/// before it can be collected.
///
/// A drop the game builds itself with [`DroppedItem::new`] or a struct
/// literal is not touched: it lasts what its `lifetime` field says.
///
/// ```rust,no_run
/// use bevy::prelude::*;
/// use voxel_framework::prelude::*;
///
/// App::new()
///     .add_plugins(DropsPlugin::<DefaultTerrainVoxel, DefaultItem>::new())
///     // Every item lying in the world stays for ten minutes.
///     .insert_resource(DropLifetime::new(600.0));
/// ```
#[derive(Resource, Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct DropLifetime {
    /// Seconds a new drop stays in the world.
    pub secs: f32,
}

impl DropLifetime {
    /// Drops that last `secs` seconds.
    pub const fn new(secs: f32) -> Self {
        Self { secs }
    }

    /// Drops that stay until they are collected.
    ///
    /// Drops are not saved, so they still end with the session. Nothing
    /// limits how many there are; a game that never expires drops decides
    /// itself when there are too many.
    pub const fn forever() -> Self {
        Self {
            secs: f32::INFINITY,
        }
    }
}

impl Default for DropLifetime {
    fn default() -> Self {
        Self::new(DROP_LIFETIME_SECS)
    }
}

/// Component on a world entity representing an uncollected item drop.
///
/// `DroppedItem` entities are spawned by `spawn_drops_system` in response to
/// [`crate::interaction::VoxelBroken`] messages and despawned by `magnet_system`
/// when either collected or expired.
///
/// The plugin spawns each drop with a [`Transform`] at the broken voxel's
/// world-space center, ready for spatial magnet logic. A game puts its own
/// items into the world with [`spawn_dropped_item`], which makes the same
/// kind of drop. Drops spawned by hand must also have a [`Transform`] to
/// take part in spatial attraction.
///
/// # Lifecycle
///
/// 1. Spawned with `velocity` set to [`DROP_SPAWN_VELOCITY`] (small upward bounce).
/// 2. Attracted toward the [`ItemCollector`] once within [`MagnetConfig::radius`].
/// 3. Collected when within 0.5 world units of the collector. A full inventory
///    that accepts no items leaves the drop available until pickup or expiry.
///    Partial pickups leave the unaccepted remainder in the world.
/// 4. Despawned after `lifetime` seconds regardless of collection.
#[derive(Component, Debug, Clone)]
pub struct DroppedItem<I: ItemType> {
    /// The item type carried by this drop entity.
    pub item: I,
    /// Number of items in this drop stack.  Always `>= 1`.
    pub count: u32,
    /// Current velocity in world space (units/sec).
    ///
    /// The magnet system accelerates drops inside the attraction radius and
    /// advances their position by velocity times elapsed time while a collector
    /// is available. Outside the radius, existing velocity is preserved.
    /// Game code can modify velocity for custom gravity or bounce; it should
    /// not integrate the same movement a second time.
    pub velocity: Vec3,
    /// Seconds remaining before the entity is automatically despawned.
    ///
    /// Decremented each frame. `f32::INFINITY` never expires. Default:
    /// [`DROP_LIFETIME_SECS`], or [`DropLifetime`] for a drop the framework
    /// makes.
    pub lifetime: f32,
}

impl<I: ItemType> DroppedItem<I> {
    /// An ordinary drop of `count` items: [`DROP_SPAWN_VELOCITY`] and
    /// [`DROP_LIFETIME_SECS`].
    ///
    /// This does not read [`DropLifetime`]; [`spawn_dropped_item`] does. The
    /// fields are public; change them on the result for a drop that should
    /// last longer or start at rest.
    pub fn new(item: I, count: u32) -> Self {
        Self {
            item,
            count,
            velocity: DROP_SPAWN_VELOCITY,
            lifetime: DROP_LIFETIME_SECS,
        }
    }
}

/// Puts `count` of `item` into the world at `position` as an ordinary drop.
///
/// This is how the framework itself makes the drops of a broken voxel, so the
/// result is drawn by [`DropVisualPlugin`](crate::items::DropVisualPlugin),
/// attracted, collected and expired like them. Returns the new entity. The
/// drop lasts [`DROP_LIFETIME_SECS`], or what [`DropLifetime`] says when the
/// game inserted it. A
/// `count` of zero or an empty item gives a drop that carries nothing; do not
/// spawn one.
///
/// ```rust,no_run
/// use bevy::prelude::*;
/// use voxel_framework::items::{DefaultItem, spawn_dropped_item};
///
/// fn reward(mut commands: Commands) {
///     spawn_dropped_item(&mut commands, DefaultItem::IronOre, 3, Vec3::new(8.0, 20.0, 8.0));
/// }
/// ```
pub fn spawn_dropped_item<I: ItemType>(
    commands: &mut Commands,
    item: I,
    count: u32,
    position: Vec3,
) -> Entity {
    let mut drop = commands.spawn((
        DroppedItem::new(item, count),
        Transform::from_translation(position),
    ));
    drop.queue(apply_drop_lifetime::<I>);
    drop.id()
}

/// Gives a drop that was just spawned the lifetime of [`DropLifetime`], when
/// the game inserted one. Runs as a command right after the spawn, so a
/// component the caller inserts afterwards replaces it.
pub(super) fn apply_drop_lifetime<I: ItemType>(mut drop: EntityWorldMut) {
    let Some(secs) = drop
        .world()
        .get_resource::<DropLifetime>()
        .map(|lifetime| lifetime.secs)
    else {
        return;
    };
    if let Some(mut dropped) = drop.get_mut::<DroppedItem<I>>() {
        dropped.lifetime = secs;
    }
}

/// Tag component marking the entity that attracts and collects nearby [`DroppedItem`] entities.
///
/// Add this component to the player entity after spawning it.  Only one
/// collector entity is supported; `magnet_system` uses
/// [`bevy::ecs::query::QuerySingleError`] and silently skips collection if
/// zero or more than one entity carries this tag.
///
/// # Examples
///
/// ```rust,no_run
/// use bevy::prelude::*;
/// use voxel_framework::items::ItemCollector;
///
/// fn spawn_player(mut commands: Commands) {
///     commands.spawn((Transform::default(), ItemCollector));
/// }
/// ```
#[derive(Component, Default)]
pub struct ItemCollector;

// ─── Systems ─────────────────────────────────────────────────────────────────

/// Reads [`VoxelBroken`] messages and spawns the drops of each broken voxel
/// from [`BlockDropRegistry`]. Without a [`BlockRegistry`] nothing drops.
fn spawn_drops_system<V: VoxelType, I: ItemType>(
    mut broken_reader: MessageReader<VoxelBroken>,
    blocks: Option<Res<BlockRegistry<V>>>,
    drops: Res<BlockDropRegistry<I>>,
    mut commands: Commands,
) {
    let Some(blocks) = blocks else {
        broken_reader.clear();
        return;
    };
    for event in broken_reader.read() {
        // Use world position bits as a deterministic seed.
        let seed = {
            let x = event.world_pos.x.to_bits() as u64;
            let y = event.world_pos.y.to_bits() as u64;
            let z = event.world_pos.z.to_bits() as u64;
            x.wrapping_mul(1000003)
                .wrapping_add(y.wrapping_mul(1000033))
                .wrapping_add(z)
        };

        let voxel = V::from_byte(event.voxel_byte);
        for (item, count) in drops.drops_for_voxel(voxel, &blocks, seed) {
            spawn_dropped_item(&mut commands, item, count, event.world_pos);
        }
    }
}

/// Applies magnet force toward [`ItemCollector`] and picks up items within
/// pickup range, adding them to the hotbar of the [`PlayerInventory`] and
/// emitting [`ItemPickedUp`].
fn magnet_system<I: ItemType>(
    time: Res<Time>,
    config: Res<MagnetConfig>,
    collector_query: Query<&Transform, (With<ItemCollector>, Without<DroppedItem<I>>)>,
    mut item_query: Query<(Entity, &mut DroppedItem<I>, Option<&mut Transform>)>,
    mut container_query: Query<&mut PlayerInventory<I>>,
    mut pickup_writer: MessageWriter<ItemPickedUp<I>>,
    mut sfx_writer: MessageWriter<SfxRequest>,
    mut commands: Commands,
) {
    let collector_pos = collector_query
        .single()
        .ok()
        .map(|transform| transform.translation);
    let dt = time.delta_secs();

    for (entity, mut dropped, transform_opt) in item_query.iter_mut() {
        // Tick lifetime.
        dropped.lifetime -= dt;
        if dropped.lifetime <= 0.0 {
            commands.entity(entity).despawn();
            continue;
        }

        // Expiration is independent of the single-collector spatial contract.
        let Some(collector_pos) = collector_pos else {
            continue;
        };

        // If entity has no transform we can't do spatial logic — skip.
        let Some(mut transform) = transform_opt else {
            continue;
        };

        let item_pos = transform.translation;
        let diff = collector_pos - item_pos;
        let dist = diff.length();

        if dist < 0.5 {
            // Close enough — pick up into the player inventory.
            let Ok(mut container) = container_query.single_mut() else {
                continue;
            };
            let added = dropped.count - container.add(dropped.item, dropped.count);
            if added == 0 {
                continue;
            }
            dropped.count -= added;
            pickup_writer.write(ItemPickedUp {
                item: dropped.item,
                count: added,
            });
            sfx_writer.write(SfxRequest {
                event: SfxEvent::ItemPickup,
                position: Some(item_pos),
            });
            if dropped.count == 0 {
                commands.entity(entity).despawn();
            }
            continue;
        } else if dist < config.radius {
            // Apply attraction force.
            let dir = diff / dist;
            dropped.velocity += dir * config.force * dt;
        }
        transform.translation += dropped.velocity * dt;
    }
}

// ─── DropsPlugin ─────────────────────────────────────────────────────────────

/// Plugin that wires up the full item-drop pipeline for voxel type `V` and
/// item type `I`.
///
/// Registering this plugin inserts the following resources (with defaults) and
/// systems into the Bevy [`App`]:
///
/// | Resource | Purpose |
/// |---|---|
/// | [`BlockDropRegistry<I>`] | Empty unless the game or [`crate::content::BlockDropContentPlugin`] made one; register drops in a `Startup` system |
/// | [`MagnetConfig`] | Tunable attraction radius and force |
///
/// Drops are rolled from [`BlockDropRegistry::drops_for_voxel`], so the
/// broken voxel needs a definition in the [`BlockRegistry<V>`] of
/// [`crate::content::VoxelContentPlugin`]; without that resource nothing
/// drops.
///
/// It also registers the [`crate::items::inventory::ItemPickedUp<I>`] and
/// [`SfxRequest`] message types and adds `spawn_drops_system` and
/// `magnet_system` to the `Update` schedule. Each collected drop writes an
/// `ItemPickedUp<I>` and an [`SfxRequest`] for [`SfxEvent::ItemPickup`] at the
/// position of the drop.
///
/// **This plugin is NOT included in [`crate::VoxelPlugin`]**; add it
/// separately in game code:
///
/// ```rust,no_run
/// use bevy::prelude::*;
/// use voxel_framework::content::{
///     BlockDefinition, BlockDropContentPlugin, BlockDropDefinition, BlockDropRegistry,
///     BlockRegistry, VoxelContentPlugin,
/// };
/// use voxel_framework::items::{DefaultItem, DropsPlugin};
/// use voxel_framework::voxel::DefaultTerrainVoxel;
///
/// fn register_drops(
///     mut blocks: ResMut<BlockRegistry<DefaultTerrainVoxel>>,
///     mut drops: ResMut<BlockDropRegistry<DefaultItem>>,
/// ) {
///     blocks
///         .register(BlockDefinition::new("stone", DefaultTerrainVoxel::Stone))
///         .unwrap();
///     drops.register_drop("stone", BlockDropDefinition::fixed(DefaultItem::Cobblestone, 1));
/// }
///
/// App::new()
///     .add_plugins(VoxelContentPlugin::<DefaultTerrainVoxel>::new())
///     .add_plugins(BlockDropContentPlugin::<DefaultItem>::new())
///     .add_plugins(DropsPlugin::<DefaultTerrainVoxel, DefaultItem>::new())
///     .add_systems(Startup, register_drops);
/// ```
pub struct DropsPlugin<V: VoxelType, I: ItemType> {
    _marker: PhantomData<(V, I)>,
}

impl<V: VoxelType, I: ItemType> DropsPlugin<V, I> {
    /// Creates a new `DropsPlugin`.
    pub fn new() -> Self {
        Self {
            _marker: PhantomData,
        }
    }
}

impl<V: VoxelType, I: ItemType> Default for DropsPlugin<V, I> {
    fn default() -> Self {
        Self::new()
    }
}

impl<V: VoxelType, I: ItemType> Plugin for DropsPlugin<V, I> {
    fn build(&self, app: &mut App) {
        app.init_resource::<BlockDropRegistry<I>>();
        app.init_resource::<MagnetConfig>();
        app.add_message::<ItemPickedUp<I>>();
        app.add_message::<SfxRequest>();
        app.add_systems(Update, spawn_drops_system::<V, I>);
        app.add_systems(Update, magnet_system::<I>);
    }
}

// ─── Tests ───────────────────────────────────────────────────────────────────

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::content::{BlockDefinition, BlockDropDefinition, DropCount};
    use crate::items::DefaultItem;
    use crate::voxel::DefaultTerrainVoxel;

    /// Defines the terrain voxel of `byte` as a block (if it is not one yet)
    /// whose drop is `min..=max` of `item`.
    pub(crate) fn drop_rule(app: &mut App, byte: u8, item: DefaultItem, min: u32, max: u32) {
        let voxel = DefaultTerrainVoxel::from_byte(byte);
        let id = voxel.name().to_lowercase();
        let world = app.world_mut();
        let mut blocks = world.get_resource_or_init::<BlockRegistry<DefaultTerrainVoxel>>();
        if blocks.get(&id).is_none() {
            blocks
                .register(BlockDefinition::new(id.clone(), voxel))
                .unwrap();
        }
        world
            .resource_mut::<BlockDropRegistry<DefaultItem>>()
            .register_drop(
                id,
                BlockDropDefinition::new(item, DropCount::range(min, max)),
            );
    }

    fn drop_count(app: &mut App) -> usize {
        let world = app.world_mut();
        world
            .query::<&DroppedItem<DefaultItem>>()
            .iter(world)
            .count()
    }

    #[test]
    fn a_broken_voxel_whose_block_has_no_drops_drops_nothing() {
        let mut app = App::new();
        app.init_resource::<Time>()
            .add_message::<VoxelBroken>()
            .add_plugins(DropsPlugin::<DefaultTerrainVoxel, DefaultItem>::new());
        drop_rule(&mut app, 7, DefaultItem::Coal, 1, 1);
        // Dirt (byte 2) is not a block; sand (byte 4) is a block without
        // drops. Both bytes are also item bytes.
        app.world_mut()
            .resource_mut::<BlockRegistry<DefaultTerrainVoxel>>()
            .register(BlockDefinition::new("sand", DefaultTerrainVoxel::Sand))
            .unwrap();
        app.world_mut().write_message(broken_voxel(Vec3::ZERO, 2));
        app.world_mut().write_message(broken_voxel(Vec3::ONE, 4));

        app.update();

        assert_eq!(drop_count(&mut app), 0);
    }

    #[test]
    fn without_a_block_registry_nothing_drops() {
        let mut app = App::new();
        app.init_resource::<Time>()
            .add_message::<VoxelBroken>()
            .add_plugins(DropsPlugin::<DefaultTerrainVoxel, DefaultItem>::new());
        app.world_mut().write_message(broken_voxel(Vec3::ZERO, 2));

        app.update();

        assert_eq!(drop_count(&mut app), 0);
    }

    #[test]
    fn the_plugin_keeps_a_drop_registry_the_game_filled() {
        let mut drops = BlockDropRegistry::<DefaultItem>::default();
        drops.register_drop("gravel", BlockDropDefinition::fixed(DefaultItem::Coal, 3));
        let mut app = App::new();
        app.init_resource::<Time>()
            .add_message::<VoxelBroken>()
            .insert_resource(drops)
            .add_plugins(DropsPlugin::<DefaultTerrainVoxel, DefaultItem>::new());
        let mut blocks = BlockRegistry::<DefaultTerrainVoxel>::default();
        blocks
            .register(BlockDefinition::new("gravel", DefaultTerrainVoxel::Gravel))
            .unwrap();
        app.insert_resource(blocks);
        app.world_mut().write_message(broken_voxel(Vec3::ZERO, 7));

        app.update();

        let world = app.world_mut();
        let drop = world
            .query::<&DroppedItem<DefaultItem>>()
            .single(world)
            .unwrap();
        assert_eq!((drop.item, drop.count), (DefaultItem::Coal, 3));
    }

    fn broken_voxel(world_pos: Vec3, voxel_byte: u8) -> VoxelBroken {
        VoxelBroken {
            chunk_coord: IVec3::ZERO,
            local: (0, 0, 0),
            world_pos,
            voxel_byte,
        }
    }

    #[test]
    fn a_drop_made_by_the_game_is_the_same_as_the_drop_of_a_broken_voxel() {
        let mut app = App::new();
        app.init_resource::<Time>()
            .add_message::<VoxelBroken>()
            .add_plugins(DropsPlugin::<DefaultTerrainVoxel, DefaultItem>::new());
        drop_rule(&mut app, 7, DefaultItem::Coal, 2, 2);
        app.world_mut()
            .write_message(broken_voxel(Vec3::new(1.0, 2.0, 3.0), 7));
        app.update();
        let mut query = app.world_mut().query::<&DroppedItem<DefaultItem>>();
        let from_voxel = query.single(app.world()).unwrap().clone();

        let by_hand = DroppedItem::new(DefaultItem::Coal, 2);

        assert_eq!(from_voxel.item, by_hand.item);
        assert_eq!(from_voxel.count, by_hand.count);
        assert_eq!(from_voxel.velocity, by_hand.velocity);
        // The magnet system of the same frame counted no time: `Time` did
        // not advance.
        assert_eq!(from_voxel.lifetime, by_hand.lifetime);
        // The values every drop had before these names existed.
        assert_eq!(by_hand.velocity, Vec3::new(0.0, 2.0, 0.0));
        assert_eq!(by_hand.lifetime, 60.0);
    }

    #[test]
    fn spawn_dropped_item_puts_an_ordinary_drop_at_the_position() {
        let position = Vec3::new(-4.0, 9.0, 2.5);
        let mut app = App::new();
        app.add_systems(Update, move |mut commands: Commands| {
            spawn_dropped_item(&mut commands, DefaultItem::IronOre, 3, position);
        });

        app.update();

        let mut query = app
            .world_mut()
            .query::<(&DroppedItem<DefaultItem>, &Transform)>();
        let (drop, transform) = query.single(app.world()).unwrap();
        assert_eq!((drop.item, drop.count), (DefaultItem::IronOre, 3));
        assert_eq!(drop.velocity, DROP_SPAWN_VELOCITY);
        assert_eq!(drop.lifetime, DROP_LIFETIME_SECS);
        assert_eq!(transform.translation, position);
    }

    /// An app with the drops plugin, a drop table that maps voxel byte 7
    /// to two coal, and a `Time` that does not advance.
    fn app_with_coal_table() -> App {
        let mut app = App::new();
        app.init_resource::<Time>()
            .add_message::<VoxelBroken>()
            .add_plugins(DropsPlugin::<DefaultTerrainVoxel, DefaultItem>::new());
        drop_rule(&mut app, 7, DefaultItem::Coal, 2, 2);
        app
    }

    fn lifetimes(app: &mut App) -> Vec<f32> {
        let mut query = app.world_mut().query::<&DroppedItem<DefaultItem>>();
        let mut found: Vec<f32> = query.iter(app.world()).map(|drop| drop.lifetime).collect();
        found.sort_by(f32::total_cmp);
        found
    }

    #[test]
    fn no_plugin_inserts_a_drop_lifetime() {
        let app = app_with_coal_table();

        assert!(app.world().get_resource::<DropLifetime>().is_none());
        assert_eq!(DropLifetime::default().secs, DROP_LIFETIME_SECS);
    }

    #[test]
    fn the_drop_of_a_broken_voxel_lasts_what_the_game_chose() {
        let mut app = app_with_coal_table();
        app.insert_resource(DropLifetime::new(300.0));

        app.world_mut()
            .write_message(broken_voxel(Vec3::new(1.0, 2.0, 3.0), 7));
        app.update();

        assert_eq!(lifetimes(&mut app), vec![300.0]);
    }

    #[test]
    fn a_drop_made_by_the_game_lasts_what_the_game_chose() {
        let mut app = App::new();
        app.insert_resource(DropLifetime::new(15.0));
        app.add_systems(Update, |mut commands: Commands| {
            spawn_dropped_item(&mut commands, DefaultItem::IronOre, 3, Vec3::ZERO);
        });

        app.update();

        assert_eq!(lifetimes(&mut app), vec![15.0]);
    }

    #[test]
    fn a_new_drop_lifetime_applies_to_later_drops_only() {
        let mut app = app_with_coal_table();
        app.world_mut()
            .write_message(broken_voxel(Vec3::new(1.0, 2.0, 3.0), 7));
        app.update();

        app.insert_resource(DropLifetime::new(300.0));
        app.world_mut()
            .write_message(broken_voxel(Vec3::new(40.0, 2.0, 3.0), 7));
        app.update();

        assert_eq!(lifetimes(&mut app), vec![DROP_LIFETIME_SECS, 300.0]);

        app.world_mut().remove_resource::<DropLifetime>();
        app.world_mut()
            .write_message(broken_voxel(Vec3::new(80.0, 2.0, 3.0), 7));
        app.update();

        assert_eq!(
            lifetimes(&mut app),
            vec![DROP_LIFETIME_SECS, DROP_LIFETIME_SECS, 300.0]
        );
    }

    #[test]
    fn a_lifetime_the_game_sets_after_the_spawn_wins() {
        let mut app = App::new();
        app.insert_resource(DropLifetime::new(300.0));
        app.add_systems(Update, |mut commands: Commands| {
            let drop = spawn_dropped_item(&mut commands, DefaultItem::IronOre, 3, Vec3::ZERO);
            commands.entity(drop).insert(DroppedItem {
                item: DefaultItem::IronOre,
                count: 3,
                velocity: Vec3::ZERO,
                lifetime: 5.0,
            });
        });

        app.update();

        assert_eq!(lifetimes(&mut app), vec![5.0]);
    }

    #[test]
    fn a_drop_that_lasts_forever_is_never_expired() {
        let mut app = app_with_coal_table();
        app.insert_resource(DropLifetime::forever());
        app.world_mut()
            .write_message(broken_voxel(Vec3::new(1.0, 2.0, 3.0), 7));
        app.update();

        for _ in 0..3 {
            app.world_mut()
                .resource_mut::<Time>()
                .advance_by(std::time::Duration::from_secs(100_000));
            app.update();
        }

        assert_eq!(lifetimes(&mut app), vec![f32::INFINITY]);
    }

    #[test]
    fn a_drop_lifetime_of_zero_or_less_removes_the_drop_at_the_first_update() {
        for secs in [0.0, -5.0] {
            let mut app = app_with_coal_table();
            // A collector on the drop: expiry wins over collection.
            let player = app
                .world_mut()
                .spawn((
                    ItemCollector,
                    Transform::from_translation(Vec3::new(1.0, 2.0, 3.0)),
                    crate::items::PlayerInventory::<DefaultItem>::new(),
                ))
                .id();
            app.insert_resource(DropLifetime::new(secs));
            app.world_mut()
                .write_message(broken_voxel(Vec3::new(1.0, 2.0, 3.0), 7));

            // The spawn is applied at the end of this update.
            app.update();
            assert_eq!(lifetimes(&mut app), vec![secs], "secs = {secs}");

            // `Time` does not advance: the first update of the drops removes it.
            app.update();
            assert!(lifetimes(&mut app).is_empty(), "secs = {secs}");
            let container = app
                .world()
                .get::<crate::items::PlayerInventory<DefaultItem>>(player)
                .unwrap();
            assert_eq!(container.count_of(DefaultItem::Coal), 0, "secs = {secs}");
            let picked = app
                .world()
                .resource::<Messages<ItemPickedUp<DefaultItem>>>()
                .len();
            assert_eq!(picked, 0, "secs = {secs}");
        }
    }

    #[test]
    fn a_drop_made_by_the_game_is_collected_like_any_other() {
        let mut app = App::new();
        app.init_resource::<Time>()
            .add_message::<VoxelBroken>()
            .add_plugins(DropsPlugin::<DefaultTerrainVoxel, DefaultItem>::new());
        let player = app
            .world_mut()
            .spawn((
                ItemCollector,
                Transform::default(),
                crate::items::PlayerInventory::<DefaultItem>::new(),
            ))
            .id();
        let mut commands = app.world_mut().commands();
        spawn_dropped_item(
            &mut commands,
            DefaultItem::IronOre,
            3,
            Vec3::new(0.1, 0.0, 0.0),
        );
        app.world_mut().flush();

        app.update();

        let container = app
            .world()
            .get::<crate::items::PlayerInventory<DefaultItem>>(player)
            .unwrap();
        assert_eq!(container.count_of(DefaultItem::IronOre), 3);
        let picked = app
            .world()
            .resource::<Messages<ItemPickedUp<DefaultItem>>>()
            .len();
        assert_eq!(picked, 1);
        let mut drops = app.world_mut().query::<&DroppedItem<DefaultItem>>();
        assert_eq!(drops.iter(app.world()).count(), 0);
    }

    /// `ItemPickup` requests written so far, with their positions.
    fn pickup_requests(app: &App) -> Vec<Option<Vec3>> {
        let messages = app.world().resource::<Messages<SfxRequest>>();
        messages
            .get_cursor()
            .read(messages)
            .filter(|r| r.event == SfxEvent::ItemPickup)
            .map(|r| r.position)
            .collect()
    }

    fn app_with_drop_next_to_collector(full: bool, drop_pos: Vec3) -> App {
        let mut app = App::new();
        app.init_resource::<Time>()
            .add_message::<VoxelBroken>()
            .add_plugins(DropsPlugin::<DefaultTerrainVoxel, DefaultItem>::new());
        let mut inventory = crate::items::PlayerInventory::<DefaultItem>::new();
        if full {
            // Every hotbar slot holds another item: the drop has no room.
            for item in [
                DefaultItem::Dirt,
                DefaultItem::Sand,
                DefaultItem::Wood,
                DefaultItem::Gravel,
                DefaultItem::Snow,
                DefaultItem::CoalOre,
                DefaultItem::Cobblestone,
                DefaultItem::Sandstone,
                DefaultItem::Planks,
            ] {
                assert_eq!(inventory.add(item, 1), 0);
            }
            assert_eq!(inventory.clone().add(DefaultItem::IronOre, 3), 3);
        }
        app.world_mut()
            .spawn((ItemCollector, Transform::default(), inventory));
        let mut commands = app.world_mut().commands();
        spawn_dropped_item(&mut commands, DefaultItem::IronOre, 3, drop_pos);
        app.world_mut().flush();
        app
    }

    #[test]
    fn collecting_a_drop_requests_the_pickup_sound_at_the_drop() {
        let drop_pos = Vec3::new(0.1, 0.0, 0.0);
        let mut app = app_with_drop_next_to_collector(false, drop_pos);
        app.update();
        assert_eq!(pickup_requests(&app), vec![Some(drop_pos)]);
    }

    #[test]
    fn a_full_container_requests_no_pickup_sound() {
        let mut app = app_with_drop_next_to_collector(true, Vec3::new(0.1, 0.0, 0.0));
        app.update();
        assert!(pickup_requests(&app).is_empty());
    }

    #[test]
    fn drops_expire_without_a_unique_collector_or_transform() {
        for collectors in [0, 2] {
            let mut app = App::new();
            app.init_resource::<Time>()
                .add_message::<VoxelBroken>()
                .add_plugins(DropsPlugin::<DefaultTerrainVoxel, DefaultItem>::new());
            for _ in 0..collectors {
                app.world_mut().spawn((ItemCollector, Transform::default()));
            }
            let mut entities = Vec::new();
            for positioned in [false, true] {
                let mut entity = app.world_mut().spawn(DroppedItem {
                    item: DefaultItem::RockFragment,
                    count: 3,
                    velocity: Vec3::ZERO,
                    lifetime: 0.2,
                });
                if positioned {
                    entity.insert(Transform::default());
                }
                entities.push(entity.id());
            }
            app.world_mut()
                .resource_mut::<Time>()
                .advance_by(std::time::Duration::from_millis(100));
            app.update();
            for &entity in &entities {
                let drop = app.world().get::<DroppedItem<DefaultItem>>(entity).unwrap();
                assert!((drop.lifetime - 0.1).abs() < 0.0001);
                assert_eq!(drop.count, 3);
            }
            app.update();
            for entity in entities {
                assert!(app.world().get_entity(entity).is_err());
            }
            assert!(
                app.world()
                    .resource::<Messages<ItemPickedUp<DefaultItem>>>()
                    .is_empty()
            );
        }
    }

    #[test]
    fn broken_voxel_spawns_one_mapped_drop_at_world_position() {
        let mut app = App::new();
        app.init_resource::<Time>()
            .add_message::<VoxelBroken>()
            .add_plugins(DropsPlugin::<DefaultTerrainVoxel, DefaultItem>::new());
        drop_rule(&mut app, 1, DefaultItem::RockFragment, 1, 1);
        let position = Vec3::new(18.5, -12.5, 36.5);
        app.world_mut().write_message(VoxelBroken {
            chunk_coord: IVec3::new(1, -1, 2),
            local: (2, 3, 4),
            world_pos: position,
            voxel_byte: 1,
        });

        app.update();

        let world = app.world_mut();
        let mut query = world.query::<(&DroppedItem<DefaultItem>, Option<&Transform>)>();
        let drops: Vec<_> = query.iter(world).collect();
        assert_eq!(drops.len(), 1);
        assert_eq!(drops[0].0.item, DefaultItem::RockFragment);
        assert_eq!(drops[0].0.count, 1);
        assert_eq!(
            drops[0]
                .1
                .expect("spawned drop must have a world position")
                .translation,
            position
        );
    }

    #[test]
    fn nearby_drop_moves_and_is_collected_once_without_attracting_distant_drop() {
        let mut app = App::new();
        app.init_resource::<Time>()
            .add_message::<VoxelBroken>()
            .add_plugins(DropsPlugin::<DefaultTerrainVoxel, DefaultItem>::new());
        let player = app
            .world_mut()
            .spawn((
                Transform::default(),
                ItemCollector,
                crate::items::PlayerInventory::<DefaultItem>::new(),
            ))
            .id();
        let spawn_drop = |world: &mut World, position| {
            world
                .spawn((
                    DroppedItem {
                        item: DefaultItem::RockFragment,
                        count: 1,
                        velocity: Vec3::ZERO,
                        lifetime: 60.0,
                    },
                    Transform::from_translation(position),
                ))
                .id()
        };
        let nearby = spawn_drop(app.world_mut(), Vec3::new(2.0, 0.0, 0.0));
        let distant_position = Vec3::new(8.0, 0.0, 0.0);
        let distant = spawn_drop(app.world_mut(), distant_position);
        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(std::time::Duration::from_millis(100));

        app.update();
        assert!(
            app.world()
                .get::<Transform>(nearby)
                .unwrap()
                .translation
                .length()
                < 2.0,
            "nearby drop must move toward the collector"
        );

        let mut pickups = Vec::new();
        for _ in 0..30 {
            app.world_mut()
                .resource_mut::<Time>()
                .advance_by(std::time::Duration::from_millis(100));
            app.update();
            pickups.extend(
                app.world_mut()
                    .resource_mut::<Messages<ItemPickedUp<DefaultItem>>>()
                    .drain(),
            );
        }
        assert!(app.world().get_entity(nearby).is_err());
        assert_eq!(
            app.world()
                .get::<crate::items::PlayerInventory<DefaultItem>>(player)
                .unwrap()
                .count_of(DefaultItem::RockFragment),
            1
        );
        assert_eq!(pickups.len(), 1);
        assert_eq!(pickups[0].item, DefaultItem::RockFragment);
        assert_eq!(pickups[0].count, 1);
        assert_eq!(
            app.world().get::<Transform>(distant).unwrap().translation,
            distant_position
        );
        assert_eq!(
            app.world()
                .get::<DroppedItem<DefaultItem>>(distant)
                .unwrap()
                .velocity,
            Vec3::ZERO
        );
    }

    #[test]
    fn partial_pickup_retains_remainder_until_inventory_has_room() {
        let mut app = App::new();
        app.init_resource::<Time>()
            .add_message::<VoxelBroken>()
            .add_plugins(DropsPlugin::<DefaultTerrainVoxel, DefaultItem>::new());
        let item = DefaultItem::RockFragment;
        let mut container = crate::items::PlayerInventory::<DefaultItem>::with_hotbar_slots(1);
        // Published inventories use u32 aggregate quantities: leave room for one.
        assert_eq!(container.add(item, u32::MAX - 1), 0);
        let player = app
            .world_mut()
            .spawn((Transform::default(), ItemCollector, container))
            .id();
        let drop = app
            .world_mut()
            .spawn((
                DroppedItem {
                    item,
                    count: 3,
                    velocity: Vec3::ZERO,
                    lifetime: 60.0,
                },
                Transform::from_xyz(0.25, 0.0, 0.0),
            ))
            .id();

        let mut total_picked_up = 0;
        for (expected_pickup, expected_remainder) in [(1, 2), (0, 2), (2, 0), (0, 0), (0, 0)] {
            if expected_pickup == 2 {
                assert_eq!(
                    app.world_mut()
                        .get_mut::<crate::items::PlayerInventory<DefaultItem>>(player)
                        .unwrap()
                        .remove(item, 2),
                    2
                );
            }
            app.world_mut()
                .resource_mut::<Time>()
                .advance_by(std::time::Duration::from_millis(100));
            app.update();
            assert_eq!(
                app.world()
                    .get::<crate::items::PlayerInventory<DefaultItem>>(player)
                    .unwrap()
                    .count_of(item),
                u32::MAX
            );
            if expected_remainder == 0 {
                assert!(app.world().get_entity(drop).is_err());
            } else {
                let retained = app
                    .world()
                    .get::<DroppedItem<DefaultItem>>(drop)
                    .expect("partial pickup must preserve the remainder");
                assert_eq!(retained.item, item);
                assert_eq!(retained.count, expected_remainder);
            }
            let pickups: Vec<_> = app
                .world_mut()
                .resource_mut::<Messages<ItemPickedUp<DefaultItem>>>()
                .drain()
                .collect();
            if expected_pickup == 0 {
                assert!(pickups.is_empty());
            } else {
                assert_eq!(pickups.len(), 1);
                assert_eq!(pickups[0].item, item);
                assert_eq!(pickups[0].count, expected_pickup);
                total_picked_up += pickups[0].count;
            }
            assert_eq!(
                total_picked_up + expected_remainder,
                3,
                "no units lost or duplicated"
            );
        }
        assert_eq!(total_picked_up, 3);
    }

    #[test]
    fn full_inventory_retains_drop_without_reporting_pickup() {
        let mut app = App::new();
        app.init_resource::<Time>()
            .add_message::<VoxelBroken>()
            .add_plugins(DropsPlugin::<DefaultTerrainVoxel, DefaultItem>::new());
        let mut container = crate::items::PlayerInventory::<DefaultItem>::with_hotbar_slots(1);
        assert_eq!(container.add(DefaultItem::IronOre, 1), 0);
        let player = app
            .world_mut()
            .spawn((Transform::default(), ItemCollector, container))
            .id();
        let drop = app
            .world_mut()
            .spawn((
                DroppedItem {
                    item: DefaultItem::RockFragment,
                    count: 3,
                    velocity: Vec3::ZERO,
                    lifetime: 60.0,
                },
                Transform::from_xyz(0.25, 0.0, 0.0),
            ))
            .id();

        for _ in 0..3 {
            app.world_mut()
                .resource_mut::<Time>()
                .advance_by(std::time::Duration::from_millis(100));
            app.update();
            let retained = app
                .world()
                .get::<DroppedItem<DefaultItem>>(drop)
                .expect("full inventory must retain the unaccepted drop");
            assert_eq!(retained.item, DefaultItem::RockFragment);
            assert_eq!(retained.count, 3);
            let inventory = &app
                .world()
                .get::<crate::items::PlayerInventory<DefaultItem>>(player)
                .unwrap();
            assert_eq!(inventory.count_of(DefaultItem::IronOre), 1);
            assert_eq!(inventory.count_of(DefaultItem::RockFragment), 0);
            assert_eq!(
                app.world_mut()
                    .resource_mut::<Messages<ItemPickedUp<DefaultItem>>>()
                    .drain()
                    .count(),
                0
            );
        }

        assert_eq!(
            app.world_mut()
                .get_mut::<crate::items::PlayerInventory<DefaultItem>>(player)
                .unwrap()
                .remove(DefaultItem::IronOre, 1),
            1
        );
        for expected_messages in [1, 0, 0] {
            app.world_mut()
                .resource_mut::<Time>()
                .advance_by(std::time::Duration::from_millis(100));
            app.update();
            assert!(app.world().get_entity(drop).is_err());
            let inventory = &app
                .world()
                .get::<crate::items::PlayerInventory<DefaultItem>>(player)
                .unwrap();
            assert_eq!(inventory.count_of(DefaultItem::RockFragment), 3);
            assert_eq!(inventory.count_of(DefaultItem::IronOre), 0);
            let pickups: Vec<_> = app
                .world_mut()
                .resource_mut::<Messages<ItemPickedUp<DefaultItem>>>()
                .drain()
                .collect();
            assert_eq!(pickups.len(), expected_messages);
            if let Some(pickup) = pickups.first() {
                assert_eq!(pickup.item, DefaultItem::RockFragment);
                assert_eq!(pickup.count, 3);
            }
        }
    }
}
