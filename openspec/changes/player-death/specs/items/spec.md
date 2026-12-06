# Items — delta for `player-death`

Adds requirements for drops made by the game and for the drops a dead player
leaves to the `items` capability. Existing requirements are unchanged.

### Requirement: One definition of an ordinary drop
`DroppedItem::new(item, count)` MUST return a drop with velocity `DROP_SPAWN_VELOCITY` and lifetime `DROP_LIFETIME_SECS`. `spawn_dropped_item(commands, item, count, position)` MUST spawn that drop with a `Transform` at `position` and return its entity. The drops of a broken voxel MUST be made the same way, so both have the same velocity and lifetime. `DROP_SPAWN_VELOCITY` MUST be `(0, 2, 0)` and `DROP_LIFETIME_SECS` MUST be `60`, the values used before this change.

#### Scenario: A drop made by the game
- GIVEN a game system that calls `spawn_dropped_item` at position P
- WHEN the commands are applied
- THEN one entity MUST exist with a `DroppedItem` of that item and count, the ordinary velocity and lifetime, and a `Transform` at P

#### Scenario: Same as a voxel drop
- GIVEN a drop from a broken voxel and a drop from `spawn_dropped_item`
- WHEN their velocity and lifetime are compared at spawn
- THEN they MUST be equal

#### Scenario: Collected like any other
- GIVEN a drop made with `spawn_dropped_item` next to the collector
- WHEN the magnet system runs
- THEN the item MUST enter the primary container and `ItemPickedUp` MUST be sent

### Requirement: Opt-in drops on death
`DeathDropsPlugin<I>` MUST NOT be part of any bundle. It MUST initialize `DeathDropsConfig` without replacing one the game inserted. For each `PlayerRespawned` it MUST turn every occupied slot of the `ContainerComponent<I>` on the `PrimaryContainer` entity into one drop at `died_at`, with the item and count of the slot and the lifetime and velocity of `DeathDropsConfig`, and MUST leave every slot empty and the capacity unchanged. The default `DeathDropsConfig` MUST equal the ordinary drop values. Without a primary container, or with an empty one, it MUST do nothing. Without the plugin a death MUST NOT change the inventory.

#### Scenario: Everything stays where the player died
- GIVEN a player carrying 5 of one item and 2 of another, and the plugin
- WHEN it dies at position P
- THEN two drops MUST exist at P with those items and counts, and the container MUST be empty with its capacity unchanged

#### Scenario: Nothing is collected back at once
- GIVEN the player carries the `ItemCollector` and dies far from its spawn point
- WHEN the frame of the death ends
- THEN the drops MUST still exist and the container MUST be empty

#### Scenario: Configured lifetime
- GIVEN `DeathDropsConfig` with a lifetime of 600 and zero velocity
- WHEN the player dies
- THEN each drop MUST have that lifetime and velocity

#### Scenario: Without the plugin
- GIVEN an app without `DeathDropsPlugin`
- WHEN the player dies
- THEN the container MUST keep its items and no drop MUST be spawned
