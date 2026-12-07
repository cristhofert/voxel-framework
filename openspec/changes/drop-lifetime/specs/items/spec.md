# Items — delta for `drop-lifetime`

Adds one requirement to the `items` capability. The requirements "One
definition of an ordinary drop" and "Opt-in drops on death" keep holding for
an app without a `DropLifetime` resource.

### Requirement: One lifetime for every drop the framework makes
No plugin MUST insert `DropLifetime`. `DropLifetime::default()` MUST hold `DROP_LIFETIME_SECS`. While a `DropLifetime` resource exists, a drop spawned by the drops of a broken voxel, by `spawn_dropped_item` or by `DeathDropsPlugin<I>` MUST start with a lifetime of `DropLifetime::secs`, and `DeathDropsConfig::lifetime` MUST NOT be used; the velocity of a death drop MUST still come from `DeathDropsConfig`. While the resource does not exist, those drops MUST start with `DROP_LIFETIME_SECS`, and the drops of a death with `DeathDropsConfig::lifetime`.

The resource MUST be read when the drop is spawned. Inserting, changing or removing it MUST NOT change the lifetime of a drop that already exists. A `DroppedItem` component the caller inserts on the entity returned by `spawn_dropped_item`, after that call, MUST replace the lifetime. `DropLifetime::forever()` MUST hold `f32::INFINITY`, and a drop with that lifetime MUST NOT be despawned by expiry.

#### Scenario: The drop of a broken voxel
- GIVEN `DropLifetime::new(300.0)` and a drop table entry for a voxel
- WHEN that voxel is broken
- THEN its drop MUST start with a lifetime of 300 seconds

#### Scenario: A drop made by the game
- GIVEN `DropLifetime::new(15.0)`
- WHEN a system calls `spawn_dropped_item`
- THEN the drop MUST start with a lifetime of 15 seconds

#### Scenario: The drops of a death
- GIVEN `DropLifetime::new(900.0)`, `DeathDropsPlugin` and a `DeathDropsConfig` with lifetime 600 and zero velocity
- WHEN the player dies carrying items
- THEN each drop MUST start with a lifetime of 900 seconds and zero velocity

#### Scenario: All alike
- GIVEN `DropLifetime::new(900.0)`
- WHEN a voxel is broken and the player dies in the same frame
- THEN the drop of the voxel and the drop of the death MUST have the same lifetime

#### Scenario: No resource
- GIVEN an app where the game never inserted `DropLifetime`
- WHEN drops are spawned
- THEN the resource MUST NOT exist and each drop MUST last what it lasted before this change

#### Scenario: A change applies to later drops
- GIVEN a drop spawned without the resource
- WHEN `DropLifetime::new(300.0)` is inserted, a second drop is spawned, the resource is removed and a third drop is spawned
- THEN the lifetimes MUST be 60, 300 and 60 seconds

#### Scenario: A lifetime set by the caller
- GIVEN `DropLifetime::new(300.0)`
- WHEN a system calls `spawn_dropped_item` and then inserts a `DroppedItem` with lifetime 5 on that entity
- THEN the drop MUST have a lifetime of 5 seconds

#### Scenario: Forever
- GIVEN `DropLifetime::forever()` and a drop
- WHEN a long time passes
- THEN the drop MUST still exist
