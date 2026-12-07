# Player death: one respawn path, the place of death, and what is left behind

Request #95. In 0.13.5 a death is handled in two places that do different
things:

- `player_fall_damage` restores health, moves the player entity to
  `PlayerHealth::spawn_position` and sends `PlayerDied`.
- `health_system` (damage messages, health set to zero by the game) restores
  health and sends `PlayerDied`, and leaves the player where it died.
  `respawn_system` then moves only `ViewerPosition`, to
  `PlayerConfig::spawn_position`, and `player_sync_viewer` moves it back.

So a player in free flight, which never lands, never respawns, although the
`PlayerHealth` documentation says it does. Nothing reports where the death
happened. And item drops can only come from a broken voxel: the initial
velocity and lifetime of a drop are literals inside `spawn_drops_system`, so a
game that wants to leave items in the world as ordinary drops has to copy them.

Scope:

- One respawn path. `respawn_system` handles every `PlayerDied`, whoever sent
  it: full health, player entity at `PlayerHealth::spawn_position`, at rest,
  viewer at the same place. `player_fall_damage` no longer moves the player.
- `PlayerRespawned { died_at, respawn_at }` message, sent once per respawn.
- Fall damage goes through `PlayerDamaged` only. Found while writing the
  tests: `player_fall_damage` took the damage from the health and also sent
  `PlayerDamaged`, which `health_system` took again, so every fall counted
  twice and a lethal fall was two deaths.
- `DROP_SPAWN_VELOCITY`, `DROP_LIFETIME_SECS`, `DroppedItem::new` and
  `spawn_dropped_item`: the one way an ordinary drop is made, used by the
  voxel drops too.
- `DeathDropsPlugin<I>` (feature `items`, added by the game, in no bundle):
  on `PlayerRespawned`, every stack of the `PrimaryContainer` becomes a drop
  at `died_at`. `DeathDropsConfig` holds the lifetime and velocity of those
  drops; its default is an ordinary drop.
- Out of scope: causes of death (oxygen, hazards) and what the game refills;
  a death screen, a delay or a countdown before the respawn; keeping part of
  the inventory; a marker or waypoint to the place of death; saving drops to
  disk; mobs; several players.

Consumer impact:

- Fix, visible: a death through `PlayerDamaged`, or through health set to
  zero, now moves the player to the spawn point. A game that worked around the
  bug by moving the player itself keeps working; its move becomes redundant.
- The viewer goes to `PlayerHealth::spawn_position`, the documented respawn
  point that a game may change at runtime, and no longer to
  `PlayerConfig::spawn_position`. They are equal unless the game changed the
  first one.
- Fix, visible in `PlayerMode::Grounded`: a fall hurts half as much as it
  did, and damage resistance applies to it.
- A game that composes the player systems by hand needs
  `player_fall_damage`, `health_system` and `respawn_system`, in that order:
  the first one alone no longer changes health or moves the player.
  `PlayerPlugin` adds the three.
- `PlayerDied` keeps its shape (a unit struct), so code that builds or matches
  it compiles. The new data is in a new message.
- Everything else is additive. A game that does not add `DeathDropsPlugin`
  keeps its inventory on death, as today.

Rollback: no saved format changes. `player_data.json` and the inventory file
are written as before; the inventory file of a player that died with
`DeathDropsPlugin` is an ordinary empty inventory. Reverting the change
restores the previous behavior with no migration.
