//! What a player leaves behind when it dies.
//!
//! [`DeathDropsPlugin`] turns everything in the player inventory into
//! ordinary drops at the place of death. It is opt-in: no bundle adds it, and
//! without it a death does not touch the inventory.
//!
//! ```rust,no_run
//! use bevy::prelude::*;
//! use voxel_framework::prelude::*;
//!
//! App::new()
//!     .add_plugins(PlayerPlugin::<DefaultVoxel>::new())
//!     .add_plugins(DropsPlugin::<DefaultTerrainVoxel, DefaultItem>::new())
//!     .add_plugins(DeathDropsPlugin::<DefaultItem>::new())
//!     // A way back that takes longer than a minute needs longer drops.
//!     .insert_resource(DeathDropsConfig {
//!         lifetime: 600.0,
//!         velocity: Vec3::ZERO,
//!     });
//! ```

use std::marker::PhantomData;

use bevy::prelude::*;

use crate::player::{PlayerRespawned, PlayerSystems, respawn_system};

use super::drops::{DROP_LIFETIME_SECS, DROP_SPAWN_VELOCITY, DroppedItem, apply_drop_lifetime};
use super::inventory::{ItemType, PlayerInventory};

/// Lifetime and velocity of the drops a dead player leaves.
///
/// The default is an ordinary drop ([`DROP_LIFETIME_SECS`],
/// [`DROP_SPAWN_VELOCITY`]). An ordinary drop is despawned after a minute and
/// moves up slowly while a collector exists, so a game where the way back to
/// the place of death is long sets a longer `lifetime` and a zero `velocity`.
///
/// `lifetime` is only for drops of a death that should last differently from
/// the others. A game that wants one duration for every item lying in the
/// world inserts [`DropLifetime`](crate::items::DropLifetime) instead; while
/// that resource exists, `lifetime` here is not used.
///
/// [`DeathDropsPlugin`] initializes it and keeps a value the game inserted
/// earlier. It can be changed at any time; a change applies to later deaths.
#[derive(Resource, Debug, Clone, Copy, PartialEq)]
pub struct DeathDropsConfig {
    /// Seconds each drop stays in the world. **Default: `60.0`.** Not used
    /// while a [`DropLifetime`](crate::items::DropLifetime) exists.
    pub lifetime: f32,
    /// Velocity of each drop when it appears. **Default: `(0, 2, 0)`.**
    pub velocity: Vec3,
}

impl Default for DeathDropsConfig {
    fn default() -> Self {
        Self {
            lifetime: DROP_LIFETIME_SECS,
            velocity: DROP_SPAWN_VELOCITY,
        }
    }
}

/// Leaves the inventory of a dead player in the world as drops.
///
/// For each [`PlayerRespawned`] message, every occupied hotbar slot of the
/// [`PlayerInventory<I>`], and its equipment slot, becomes one
/// [`DroppedItem`] at [`PlayerRespawned::died_at`], with the item and count of
/// the slot, and the slot is emptied. The number of slots and the hotbar
/// selection do not change. The drops are ordinary: they are drawn,
/// attracted, collected and expired like the drops of a broken voxel, with
/// the velocity of [`DeathDropsConfig`] and its lifetime, or the lifetime of
/// [`DropLifetime`](crate::items::DropLifetime) when the game inserted one.
///
/// The plugin reacts to the respawn, not to the death, so the player is
/// already at its spawn point when the drops appear and does not collect them
/// back at once. A player that dies within pickup range of its spawn point
/// does collect them.
///
/// It needs [`PlayerPlugin`](crate::player::PlayerPlugin), or at least
/// [`respawn_system`] and the [`PlayerRespawned`] message, and it does
/// nothing without a [`PlayerInventory`]. It is not part of any bundle: whether
/// death costs the inventory is a rule of the game.
pub struct DeathDropsPlugin<I: ItemType> {
    _marker: PhantomData<I>,
}

impl<I: ItemType> DeathDropsPlugin<I> {
    /// Creates a new `DeathDropsPlugin`.
    pub fn new() -> Self {
        Self {
            _marker: PhantomData,
        }
    }
}

impl<I: ItemType> Default for DeathDropsPlugin<I> {
    fn default() -> Self {
        Self::new()
    }
}

impl<I: ItemType> Plugin for DeathDropsPlugin<I> {
    fn build(&self, app: &mut App) {
        app.init_resource::<DeathDropsConfig>();
        app.add_message::<PlayerRespawned>();
        app.add_systems(
            Update,
            drop_inventory_on_death::<I>
                .after(respawn_system)
                .after(PlayerSystems),
        );
    }
}

fn drop_inventory_on_death<I: ItemType>(
    mut respawns: MessageReader<PlayerRespawned>,
    config: Res<DeathDropsConfig>,
    mut containers: Query<&mut PlayerInventory<I>>,
    mut commands: Commands,
) {
    for respawn in respawns.read() {
        let Ok(mut container) = containers.single_mut() else {
            continue;
        };
        for stack in container.take_all() {
            commands
                .spawn((
                    DroppedItem {
                        item: stack.item,
                        count: stack.count,
                        velocity: config.velocity,
                        lifetime: config.lifetime,
                    },
                    Transform::from_translation(respawn.died_at),
                ))
                .queue(apply_drop_lifetime::<I>);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::items::{DefaultItem, DropLifetime, DropsPlugin, ItemCollector, ItemPickedUp};
    use crate::player::{Player, PlayerDamaged, PlayerPlugin, PlayerSpawnPoint};
    use crate::voxel::DefaultVoxel;

    const DIED_AT: Vec3 = Vec3::new(800.0, -40.0, 120.0);

    /// The player plugin, the drops plugin and one player that carries the
    /// collector and the player inventory with `items`. `death_drops` says
    /// whether [`DeathDropsPlugin`] is added. Tests run only `Update`: the
    /// `Startup` systems of the player plugin touch the disk.
    fn app_with_player(items: &[(DefaultItem, u32)], death_drops: bool) -> (App, Entity) {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .add_plugins(bevy::input::InputPlugin)
            .add_plugins(crate::world::WorldPlugin)
            .add_plugins(PlayerPlugin::<DefaultVoxel>::new())
            // `DropsPlugin` reads it; `MiningPlugin` registers it in a game.
            .add_message::<crate::interaction::VoxelBroken>()
            .add_plugins(DropsPlugin::<crate::voxel::DefaultTerrainVoxel, DefaultItem>::new());
        if death_drops {
            app.add_plugins(DeathDropsPlugin::<DefaultItem>::new());
        }
        let mut container = PlayerInventory::<DefaultItem>::new();
        for &(item, count) in items {
            assert_eq!(container.add(item, count), 0);
        }
        let player = app
            .world_mut()
            .spawn((
                Player::default(),
                Transform::from_translation(DIED_AT),
                ItemCollector,
                container,
            ))
            .id();
        (app, player)
    }

    fn kill(app: &mut App) {
        app.world_mut()
            .write_message(PlayerDamaged { amount: 1000.0 });
        app.world_mut().run_schedule(Update);
    }

    /// Item, count and position of every drop, in a stable order.
    fn drops(app: &mut App) -> Vec<(DefaultItem, u32, Vec3)> {
        let mut query = app
            .world_mut()
            .query::<(&DroppedItem<DefaultItem>, &Transform)>();
        let mut found: Vec<_> = query
            .iter(app.world())
            .map(|(drop, transform)| (drop.item, drop.count, transform.translation))
            .collect();
        found.sort_by_key(|(_, count, _)| *count);
        found
    }

    fn carried(app: &App, player: Entity) -> Vec<(DefaultItem, u32)> {
        app.world()
            .get::<PlayerInventory<DefaultItem>>(player)
            .unwrap()
            .hotbar()
            .slots()
            .iter()
            .flatten()
            .map(|slot| (slot.item, slot.count))
            .collect()
    }

    #[test]
    fn everything_the_player_carried_stays_where_it_died() {
        let (mut app, player) =
            app_with_player(&[(DefaultItem::IronOre, 5), (DefaultItem::Coal, 2)], true);

        kill(&mut app);

        assert_eq!(
            drops(&mut app),
            vec![
                (DefaultItem::Coal, 2, DIED_AT),
                (DefaultItem::IronOre, 5, DIED_AT)
            ]
        );
        assert!(carried(&app, player).is_empty());
        let container = app
            .world()
            .get::<PlayerInventory<DefaultItem>>(player)
            .unwrap();
        assert_eq!(
            container.hotbar().capacity(),
            9,
            "the capacity must not change"
        );
    }

    #[test]
    fn the_equipment_is_dropped_with_the_hotbar() {
        let (mut app, player) = app_with_player(&[(DefaultItem::IronOre, 5)], true);
        app.world_mut()
            .get_mut::<PlayerInventory<DefaultItem>>(player)
            .unwrap()
            .set_equipment(Some(crate::items::InventorySlot {
                item: DefaultItem::Crystal,
                count: 1,
            }))
            .unwrap();

        kill(&mut app);

        assert_eq!(
            drops(&mut app),
            vec![
                (DefaultItem::Crystal, 1, DIED_AT),
                (DefaultItem::IronOre, 5, DIED_AT)
            ]
        );
        let inventory = app
            .world()
            .get::<PlayerInventory<DefaultItem>>(player)
            .unwrap();
        assert!(inventory.equipment().is_none());
        assert!(carried(&app, player).is_empty());
    }

    #[test]
    fn the_respawned_player_does_not_collect_its_drops_back() {
        let (mut app, player) = app_with_player(&[(DefaultItem::IronOre, 5)], true);

        kill(&mut app);
        // More frames with the magnet running: the player is at its spawn
        // point, far from the drops.
        app.world_mut().run_schedule(Update);
        app.world_mut().run_schedule(Update);

        assert_eq!(drops(&mut app).len(), 1);
        assert!(carried(&app, player).is_empty());
        let picked = app
            .world()
            .resource::<Messages<ItemPickedUp<DefaultItem>>>()
            .len();
        assert_eq!(picked, 0);
    }

    #[test]
    fn the_drops_of_a_death_are_ordinary_by_default() {
        let (mut app, _) = app_with_player(&[(DefaultItem::IronOre, 5)], true);

        kill(&mut app);

        let mut query = app.world_mut().query::<&DroppedItem<DefaultItem>>();
        let drop = query.single(app.world()).unwrap();
        let ordinary = DroppedItem::new(DefaultItem::IronOre, 5);
        assert_eq!(drop.velocity, ordinary.velocity);
        // The magnet system of the same frame may already have counted time.
        assert!((ordinary.lifetime - drop.lifetime).abs() < 1.0);
    }

    #[test]
    fn the_game_sets_how_long_the_drops_of_a_death_last() {
        let (mut app, _) = app_with_player(&[(DefaultItem::IronOre, 5)], true);
        app.insert_resource(DeathDropsConfig {
            lifetime: 600.0,
            velocity: Vec3::ZERO,
        });

        kill(&mut app);

        let mut query = app.world_mut().query::<&DroppedItem<DefaultItem>>();
        let drop = query.single(app.world()).unwrap();
        assert_eq!(drop.velocity, Vec3::ZERO);
        assert!((600.0 - drop.lifetime).abs() < 1.0);
    }

    #[test]
    fn a_drop_lifetime_of_the_game_applies_to_the_drops_of_a_death() {
        let (mut app, _) = app_with_player(&[(DefaultItem::IronOre, 5)], true);
        app.insert_resource(DropLifetime::new(900.0));

        kill(&mut app);

        let mut query = app.world_mut().query::<&DroppedItem<DefaultItem>>();
        let drop = query.single(app.world()).unwrap();
        assert!((900.0 - drop.lifetime).abs() < 1.0);
    }

    #[test]
    fn a_drop_lifetime_of_the_game_wins_over_the_lifetime_of_the_death_config() {
        let (mut app, _) = app_with_player(&[(DefaultItem::IronOre, 5)], true);
        app.insert_resource(DeathDropsConfig {
            lifetime: 600.0,
            velocity: Vec3::ZERO,
        });
        app.insert_resource(DropLifetime::new(900.0));

        kill(&mut app);

        let mut query = app.world_mut().query::<&DroppedItem<DefaultItem>>();
        let drop = query.single(app.world()).unwrap();
        assert!((900.0 - drop.lifetime).abs() < 1.0);
        // The velocity still comes from the death config.
        assert_eq!(drop.velocity, Vec3::ZERO);
    }

    #[test]
    fn with_a_drop_lifetime_every_drop_lasts_the_same() {
        let (mut app, _) = app_with_player(&[(DefaultItem::IronOre, 5)], true);
        app.insert_resource(DropLifetime::new(900.0));
        crate::items::drops::tests::drop_rule(&mut app, 7, DefaultItem::Coal, 2, 2);
        // Far from the respawn point, so the collector does not take it.
        app.world_mut()
            .write_message(crate::interaction::VoxelBroken {
                chunk_coord: IVec3::ZERO,
                local: (0, 0, 0),
                voxel_byte: 7,
                world_pos: DIED_AT + Vec3::X * 30.0,
            });

        kill(&mut app);

        let mut query = app.world_mut().query::<&DroppedItem<DefaultItem>>();
        let lifetimes: Vec<f32> = query.iter(app.world()).map(|drop| drop.lifetime).collect();
        assert_eq!(lifetimes.len(), 2);
        assert_eq!(lifetimes[0], lifetimes[1]);
        assert!((900.0 - lifetimes[0]).abs() < 1.0);
    }

    #[test]
    fn the_plugin_keeps_a_config_the_game_inserted_first() {
        let config = DeathDropsConfig {
            lifetime: 5.0,
            velocity: Vec3::X,
        };
        let mut app = App::new();
        app.insert_resource(config)
            .add_plugins(DeathDropsPlugin::<DefaultItem>::new());

        assert_eq!(*app.world().resource::<DeathDropsConfig>(), config);
    }

    #[test]
    fn without_the_plugin_a_death_does_not_touch_the_inventory() {
        let (mut app, player) = app_with_player(&[(DefaultItem::IronOre, 5)], false);

        kill(&mut app);

        // The death did happen.
        assert_eq!(
            app.world().get::<Transform>(player).unwrap().translation,
            app.world().resource::<PlayerSpawnPoint>().0
        );
        assert!(drops(&mut app).is_empty());
        assert_eq!(carried(&app, player), vec![(DefaultItem::IronOre, 5)]);
    }

    #[test]
    fn a_death_with_nothing_carried_leaves_nothing() {
        let (mut app, _) = app_with_player(&[], true);

        kill(&mut app);

        assert!(drops(&mut app).is_empty());
    }

    #[test]
    fn a_death_without_a_player_inventory_is_ignored() {
        let (mut app, player) = app_with_player(&[(DefaultItem::IronOre, 5)], true);
        let inventory = app
            .world_mut()
            .entity_mut(player)
            .take::<PlayerInventory<DefaultItem>>()
            .unwrap();
        // A container of the game's own is not the player inventory.
        let mut storage = crate::items::ContainerComponent::<DefaultItem>::new(27);
        storage.0.add(DefaultItem::IronOre, 5);
        app.world_mut().entity_mut(player).insert(storage);

        kill(&mut app);

        assert!(drops(&mut app).is_empty());
        assert_eq!(inventory.count_of(DefaultItem::IronOre), 5);
    }
}
