# Drop lifetime: one duration for every item lying in the world

Request #101. In 0.13.7 two things decide how long an item stays in the
world, and a game controls only one of them:

- The drops of a broken voxel and of `spawn_dropped_item` last
  `DROP_LIFETIME_SECS`, a constant of 60 seconds.
- The drops of a death last `DeathDropsConfig::lifetime`.

A game that wants longer drops can only lengthen the drops of a death, which
makes them differ from every other drop. The request is the opposite: one
value, chosen by the game, for all of them.

Scope:

- `DropLifetime { secs }`, a resource the game inserts, with
  `DropLifetime::new(secs)` and `DropLifetime::forever()`. While it exists,
  every drop the framework makes lasts `secs`: broken voxels,
  `spawn_dropped_item`, and the drops of `DeathDropsPlugin`.
- No plugin inserts it. Without it, every drop lasts what it lasts in 0.13.7.
- Out of scope: a lifetime per item type or per source; changing the time
  left of drops already in the world; a limit on the number of drops; saving
  drops to disk; the velocity of a drop, which stays as it is.

Consumer impact:

- Additive. A game that does not insert `DropLifetime` sees no change.
- A game that inserts it and also sets `DeathDropsConfig::lifetime` gets the
  value of `DropLifetime` for the drops of a death. With both resources there
  is no way to give death drops their own duration; a game that needs that
  leaves `DropLifetime` out and keeps the 60 seconds for the other drops.
  The struct is `#[non_exhaustive]`, so a later version can add that choice.
- `spawn_dropped_item` now queues one more command after the spawn. A
  `DroppedItem` the caller inserts on the returned entity afterwards still
  replaces the lifetime.
- `DroppedItem::new` and struct literals are unchanged: a drop the game
  builds itself lasts what its `lifetime` field says.

Affected modules: `src/items/drops.rs`, `src/items/death_drops.rs`,
`src/prelude.rs`.

Rollback: nothing is saved; drops are not persisted. Reverting the change
restores the constant with no migration.
